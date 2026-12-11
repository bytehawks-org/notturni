//! Definitions of the snippets: the base ones (compiled in from `base/*.toml`) and the ones of
//! Spaces and platform (database), with the validation of their parameters.

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::LazyLock,
};
use uuid::Uuid;

/// Most parameters of one snippet.
pub const MAX_PARAMS: usize = 10;
/// Longest default value of a parameter.
pub const MAX_DEFAULT_LEN: usize = 400;
/// Longest description of a parameter.
pub const MAX_PARAM_DESCRIPTION_LEN: usize = 200;

static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{0,39}$").expect("regex valida"));

/// Text in two languages (base snippets only).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct I18nText {
    #[serde(default)]
    pub it: String,
    #[serde(default)]
    pub en: String,
}

impl I18nText {
    fn pick(&self) -> String {
        if noct_core::i18n::locale() == "en" && !self.en.is_empty() { self.en.clone() } else { self.it.clone() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Base,
    Platform,
    Space,
}

impl Scope {
    pub fn as_str(&self) -> &'static str {
        match self {
            Scope::Base => "base",
            Scope::Platform => "platform",
            Scope::Space => "space",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParamDef {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub required: bool,
}

/// A snippet ready to render.
#[derive(Debug, Clone)]
pub struct SnippetDef {
    pub id: Option<Uuid>,
    pub scope: Scope,
    pub name: String,
    pub description: String,
    pub params: Vec<ParamDef>,
    pub template_html: String,
    pub template_text: String,
    pub created_at: Option<noct_core::Timestamp>,
    pub updated_at: Option<noct_core::Timestamp>,
}

impl SnippetDef {
    pub fn render(&self) -> Value {
        json!({
            "id": self.id.unwrap_or(Uuid::nil()), "scope": self.scope.as_str(), "name": self.name,
            "description": self.description, "params": self.params, "template_html": self.template_html,
            "template_text": self.template_text, "created_at": self.created_at, "updated_at": self.updated_at,
        })
    }
}

#[derive(Deserialize)]
struct BaseParam {
    name: String,
    #[serde(default)]
    description: I18nText,
    #[serde(default)]
    default: Option<String>,
    #[serde(default)]
    required: bool,
}

#[derive(Deserialize)]
struct BaseFile {
    name: String,
    description: I18nText,
    #[serde(default)]
    params: Vec<BaseParam>,
    html: String,
    #[serde(default)]
    text: String,
}

/// Sources of the base snippets. To add one: a TOML file in `base/` and a line here.
const BASE: &[&str] = &[
    include_str!("../base/field.toml"),
    include_str!("../base/latest_posts.toml"),
    include_str!("../base/latest_media.toml"),
    include_str!("../base/latest_links.toml"),
    include_str!("../base/button.toml"),
    include_str!("../base/divider.toml"),
];

static BASE_FILES: LazyLock<Vec<BaseFile>> = LazyLock::new(|| {
    BASE.iter()
        .map(|src| toml::from_str(src).expect("snippet base: TOML valido (test `base_snippets_are_valid`)"))
        .collect()
});

/// The base snippets, with descriptions in the request language.
pub fn base() -> Vec<SnippetDef> {
    BASE_FILES
        .iter()
        .map(|f| SnippetDef {
            id: None,
            scope: Scope::Base,
            name: f.name.clone(),
            description: f.description.pick(),
            params: f
                .params
                .iter()
                .map(|p| ParamDef {
                    name: p.name.clone(),
                    description: p.description.pick(),
                    default: p.default.clone(),
                    required: p.required,
                })
                .collect(),
            template_html: f.html.trim().to_string(),
            template_text: f.text.trim().to_string(),
            created_at: None,
            updated_at: None,
        })
        .collect()
}

/// Whether `name` is the name of a base snippet (reserved).
pub fn is_base(name: &str) -> bool {
    BASE_FILES.iter().any(|f| f.name == name)
}

/// Validates the `params` of a create/update body (`None` if invalid). Absent is an empty list.
pub fn parse_params(raw: Option<&Value>) -> Option<Vec<ParamDef>> {
    let list: Vec<ParamDef> = match raw {
        None | Some(Value::Null) => return Some(Vec::new()),
        Some(v) => serde_json::from_value(v.clone()).ok()?,
    };
    if list.len() > MAX_PARAMS {
        return None;
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(list.len());
    for p in list {
        let description = p.description.trim().to_string();
        let default = p.default.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
        if !KEY.is_match(&p.name)
            || !seen.insert(p.name.clone())
            || description.chars().count() > MAX_PARAM_DESCRIPTION_LEN
            || default.as_ref().is_some_and(|d| d.chars().count() > MAX_DEFAULT_LEN || d.contains(']'))
        {
            return None;
        }
        out.push(ParamDef { name: p.name, description, default, required: p.required });
    }
    Some(out)
}

/// Why the values of a tag do not fit the parameters of the snippet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    Invalid,
    Unknown(String),
    Missing(String),
}

/// Values of the parameters for one tag: defaults, then the positional value (first
/// parameter) or the named values. Absent optional parameters are `None`.
pub fn bind(
    params: &[ParamDef],
    args: &noct_core::markdown::snippet::Args,
) -> Result<BTreeMap<String, Option<String>>, BindError> {
    use noct_core::markdown::snippet::Args;
    let mut out: BTreeMap<String, Option<String>> =
        params.iter().map(|p| (p.name.clone(), p.default.clone())).collect();
    match args {
        Args::None => {}
        Args::Invalid => return Err(BindError::Invalid),
        Args::Positional(v) => {
            let first = params.first().ok_or(BindError::Invalid)?;
            out.insert(first.name.clone(), Some(v.clone()));
        }
        Args::Named(pairs) => {
            for (k, v) in pairs {
                if !out.contains_key(k) {
                    return Err(BindError::Unknown(k.clone()));
                }
                out.insert(k.clone(), Some(v.clone()));
            }
        }
    }
    for p in params {
        if p.required && out.get(&p.name).and_then(|v| v.as_deref()).is_none_or(str::is_empty) {
            return Err(BindError::Missing(p.name.clone()));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use noct_core::markdown::snippet::Args;

    #[test]
    fn base_snippets_are_valid() {
        let all = base();
        assert_eq!(all.len(), BASE.len());
        let mut names = HashSet::new();
        for s in &all {
            assert!(names.insert(s.name.clone()), "nome duplicato {}", s.name);
            assert!(noct_core::markdown::snippet::parse_body(&s.name).0 == s.name, "nome non valido {}", s.name);
            let raw = serde_json::to_value(&s.params).unwrap();
            assert_eq!(parse_params(Some(&raw)).unwrap(), s.params, "{}", s.name);
            assert!(!s.description.is_empty() && !s.template_html.is_empty(), "{}", s.name);
            crate::engine::check_templates(&s.template_html, &s.template_text).unwrap();
        }
        assert!(is_base("latest_posts") && !is_base("mio"));
    }

    #[test]
    fn params_are_validated() {
        let ok = json!([{"name": "a", "default": " 1 ", "required": false}, {"name": "b_2"}]);
        let p = parse_params(Some(&ok)).unwrap();
        assert_eq!(p[0].default.as_deref(), Some("1"));
        assert!(parse_params(Some(&json!([{"name": "A"}]))).is_none());
        assert!(parse_params(Some(&json!([{"name": "a"}, {"name": "a"}]))).is_none());
        assert!(parse_params(Some(&json!([{"name": "a", "default": "x]"}]))).is_none());
        assert!(parse_params(Some(&json!({"name": "a"}))).is_none());
        let many: Vec<Value> = (0..11).map(|i| json!({"name": format!("p{i}")})).collect();
        assert!(parse_params(Some(&Value::Array(many))).is_none());
        assert!(parse_params(None).unwrap().is_empty());
    }

    #[test]
    fn binding_follows_defaults_positional_and_named() {
        let params = vec![
            ParamDef { name: "key".into(), description: String::new(), default: None, required: true },
            ParamDef { name: "label".into(), description: String::new(), default: Some("no".into()), required: false },
        ];
        let b = bind(&params, &Args::Positional("isbn".into())).unwrap();
        assert_eq!(b["key"].as_deref(), Some("isbn"));
        assert_eq!(b["label"].as_deref(), Some("no"));
        assert_eq!(bind(&params, &Args::None), Err(BindError::Missing("key".into())));
        let named = Args::Named(vec![("key".into(), "x".into()), ("label".into(), "yes".into())]);
        assert_eq!(bind(&params, &named).unwrap()["label"].as_deref(), Some("yes"));
        let unknown = Args::Named(vec![("nope".into(), "x".into())]);
        assert_eq!(bind(&params, &unknown), Err(BindError::Unknown("nope".into())));
        assert_eq!(bind(&[], &Args::Positional("x".into())), Err(BindError::Invalid));
    }
}
