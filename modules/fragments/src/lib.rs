//! Text fragments saved by readers on published posts.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod handlers_impl;
pub mod personal_data;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// A fragment cannot exceed this share of the post text.
pub const MAX_FRAGMENT_RATIO: f64 = 0.15;

/// Cleans and validates the text of a fragment against the raw Markdown content of the post (a
/// proxy of the rendered text: the backend does not render).
pub fn validate_text(text: &str, post_content: &str) -> Result<String, String> {
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Err(noct_core::tr!("fragments.text_empty"));
    }
    let max = ((post_content.chars().count() as f64 * MAX_FRAGMENT_RATIO) as usize).max(1);
    if cleaned.chars().count() > max {
        return Err(noct_core::tr!("fragments.text_too_long"));
    }
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments_are_cleaned_and_capped_to_fifteen_percent() {
        let post = "a".repeat(100);
        assert_eq!(validate_text("  ciao   mondo ", &post).unwrap(), "ciao mondo");
        assert!(validate_text(&"b".repeat(15), &post).is_ok());
        assert!(validate_text(&"b".repeat(16), &post).unwrap_err().contains("15%"));
        assert!(validate_text("   ", &post).is_err());
        // A very short post still allows one character
        assert!(validate_text("x", "ab").is_ok());
    }
}
