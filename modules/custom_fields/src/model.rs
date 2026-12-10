//! Field types and values. A value is stored as normalized text and returned as typed JSON.

use serde_json::Value;
use time::{Date, macros::format_description};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Text,
    Textarea,
    Number,
    Date,
    Url,
    Boolean,
    Select,
}

/// Most characters of a `text` value.
pub const MAX_TEXT: usize = 500;
/// Most characters of a `textarea` value.
pub const MAX_TEXTAREA: usize = 10_000;
/// Most characters of a `url` value.
pub const MAX_URL: usize = 2_000;
/// Most choices of a `select` field, and most characters of one choice.
pub const MAX_OPTIONS: usize = 50;
pub const MAX_OPTION_LEN: usize = 80;

impl FieldType {
    pub fn parse(raw: &str) -> Option<Self> {
        Some(match raw.trim() {
            "text" => Self::Text,
            "textarea" => Self::Textarea,
            "number" => Self::Number,
            "date" => Self::Date,
            "url" => Self::Url,
            "boolean" => Self::Boolean,
            "select" => Self::Select,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Textarea => "textarea",
            Self::Number => "number",
            Self::Date => "date",
            Self::Url => "url",
            Self::Boolean => "boolean",
            Self::Select => "select",
        }
    }
}

/// Choices of a `select` field, trimmed: `None` if they are not 1..=50 distinct non-empty strings
/// of at most 80 characters.
pub fn normalize_options(raw: &[String]) -> Option<Vec<String>> {
    let list: Vec<String> = raw.iter().map(|o| o.trim().to_string()).collect();
    if list.is_empty() || list.len() > MAX_OPTIONS {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    for o in &list {
        if o.is_empty() || o.chars().count() > MAX_OPTION_LEN || !seen.insert(o.as_str()) {
            return None;
        }
    }
    Some(list)
}

/// Outcome of the normalization of one input value.
#[derive(Debug, PartialEq)]
pub enum Normalized {
    /// Empty value (`null`, empty string): the stored value is removed.
    Clear,
    Store(String),
}

/// A value not valid for the type of the field.
#[derive(Debug, PartialEq, Eq)]
pub struct Invalid;

/// Validates and normalizes `value` for a field of type `ty` (`options` for `select`).
/// `Err(Invalid)` if the value is not valid for the type.
pub fn normalize(ty: FieldType, options: &[String], value: &Value) -> Result<Normalized, Invalid> {
    let text = |v: &Value| -> Result<Option<String>, Invalid> {
        match v {
            Value::Null => Ok(None),
            Value::String(s) if s.trim().is_empty() => Ok(None),
            Value::String(s) => Ok(Some(s.trim().to_string())),
            _ => Err(Invalid),
        }
    };
    let stored = match ty {
        FieldType::Text | FieldType::Textarea => {
            let max = if ty == FieldType::Text { MAX_TEXT } else { MAX_TEXTAREA };
            // the textarea keeps its inner line breaks
            match text(value)? {
                Some(s) if s.chars().count() <= max => {
                    Some(if ty == FieldType::Text { s.replace(['\r', '\n'], " ") } else { s })
                }
                Some(_) => return Err(Invalid),
                None => None,
            }
        }
        FieldType::Number => match value {
            Value::Null => None,
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) if s.trim().is_empty() => None,
            Value::String(s) => {
                let n: f64 = s.trim().parse().map_err(|_| Invalid)?;
                let n = serde_json::Number::from_f64(n).ok_or(Invalid)?;
                Some(canonical_number(&n))
            }
            _ => return Err(Invalid),
        },
        FieldType::Date => match text(value)? {
            Some(s) => {
                Date::parse(&s, format_description!("[year]-[month]-[day]")).map_err(|_| Invalid)?;
                Some(s)
            }
            None => None,
        },
        FieldType::Url => match text(value)? {
            Some(s) => {
                let lower = s.to_ascii_lowercase();
                let ok = (lower.starts_with("https://") || lower.starts_with("http://"))
                    && s.len() <= MAX_URL
                    && s.len() > lower.find("://").unwrap_or(0) + 3
                    && !s.chars().any(char::is_whitespace);
                if !ok {
                    return Err(Invalid);
                }
                Some(s)
            }
            None => None,
        },
        FieldType::Boolean => match value {
            Value::Null => None,
            Value::Bool(b) => Some(b.to_string()),
            _ => return Err(Invalid),
        },
        FieldType::Select => match text(value)? {
            Some(s) if options.contains(&s) => Some(s),
            Some(_) => return Err(Invalid),
            None => None,
        },
    };
    Ok(stored.map_or(Normalized::Clear, Normalized::Store))
}

/// A number written as an integer when it has no fractional part (`3`, not `3.0`).
fn canonical_number(n: &serde_json::Number) -> String {
    match n.as_f64() {
        Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => format!("{}", f as i64),
        _ => n.to_string(),
    }
}

/// Typed JSON of a stored value.
pub fn to_json(ty: FieldType, stored: &str) -> Value {
    match ty {
        FieldType::Number => serde_json::from_str::<serde_json::Number>(stored)
            .map(Value::Number)
            .unwrap_or_else(|_| Value::String(stored.to_string())),
        FieldType::Boolean => Value::Bool(stored == "true"),
        _ => Value::String(stored.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn n(ty: FieldType, v: Value) -> Result<Normalized, Invalid> {
        normalize(ty, &["a".into(), "b".into()], &v)
    }

    #[test]
    fn values_by_type() {
        assert_eq!(n(FieldType::Text, json!("  hi\nthere ")), Ok(Normalized::Store("hi there".into())));
        assert_eq!(n(FieldType::Textarea, json!("a\nb")), Ok(Normalized::Store("a\nb".into())));
        assert_eq!(n(FieldType::Text, json!("x".repeat(MAX_TEXT + 1))), Err(Invalid));
        assert_eq!(n(FieldType::Text, json!("   ")), Ok(Normalized::Clear));
        assert_eq!(n(FieldType::Number, json!(3)), Ok(Normalized::Store("3".into())));
        assert_eq!(n(FieldType::Number, json!("2.50")), Ok(Normalized::Store("2.5".into())));
        assert_eq!(n(FieldType::Number, json!("4.0")), Ok(Normalized::Store("4".into())));
        assert_eq!(n(FieldType::Number, json!("abc")), Err(Invalid));
        assert_eq!(n(FieldType::Date, json!("2026-02-28")), Ok(Normalized::Store("2026-02-28".into())));
        assert_eq!(n(FieldType::Date, json!("2026-02-30")), Err(Invalid));
        assert_eq!(
            n(FieldType::Url, json!("https://example.com/x")),
            Ok(Normalized::Store("https://example.com/x".into()))
        );
        assert_eq!(n(FieldType::Url, json!("javascript:alert(1)")), Err(Invalid));
        assert_eq!(n(FieldType::Url, json!("https://")), Err(Invalid));
        assert_eq!(n(FieldType::Boolean, json!(false)), Ok(Normalized::Store("false".into())));
        assert_eq!(n(FieldType::Boolean, json!("yes")), Err(Invalid));
        assert_eq!(n(FieldType::Select, json!("b")), Ok(Normalized::Store("b".into())));
        assert_eq!(n(FieldType::Select, json!("c")), Err(Invalid));
        assert_eq!(n(FieldType::Select, Value::Null), Ok(Normalized::Clear));
    }

    #[test]
    fn typed_output_and_options() {
        assert_eq!(to_json(FieldType::Number, "2.5"), json!(2.5));
        assert_eq!(to_json(FieldType::Boolean, "true"), json!(true));
        assert_eq!(to_json(FieldType::Date, "2026-01-01"), json!("2026-01-01"));
        assert_eq!(normalize_options(&[" a ".into(), "b".into()]), Some(vec!["a".into(), "b".into()]));
        assert_eq!(normalize_options(&["a".into(), "a".into()]), None);
        assert_eq!(normalize_options(&[]), None);
        assert_eq!(normalize_options(&[" ".into()]), None);
    }
}
