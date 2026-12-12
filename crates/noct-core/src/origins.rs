//! Extra browser origins allowed by the API CORS layer at runtime: the verified personal domains
//! of the Spaces (`custom_domains` module). The set is replaced as a whole by its owner module,
//! which refreshes it on change and periodically (several API replicas).

use std::{
    collections::HashSet,
    sync::{LazyLock, RwLock},
};

static EXTRA: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(|| RwLock::new(HashSet::new()));

/// Replaces the extra origins (`https://{domain}`).
pub fn set_extra(origins: HashSet<String>) {
    if let Ok(mut guard) = EXTRA.write() {
        *guard = origins;
    }
}

/// `true` if `origin` is one of the extra origins.
pub fn is_extra(origin: &str) -> bool {
    EXTRA.read().map(|g| g.contains(origin)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_set_is_replaced_as_a_whole() {
        set_extra(HashSet::from(["https://foo.example.com".to_string()]));
        assert!(is_extra("https://foo.example.com"));
        assert!(!is_extra("http://foo.example.com"));
        set_extra(HashSet::new());
        assert!(!is_extra("https://foo.example.com"));
    }
}
