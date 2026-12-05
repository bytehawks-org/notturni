//! Request language: the supported locales, the task-local that carries the language of
//! the request being served and the `Accept-Language` parser.
//!
//! This lives here (the lowest crate) so that both `noct-security` validators and every
//! other crate can read the same value. `noct-core` re-exports it and adds the axum
//! middleware and the `tr!` macro.

/// Supported locales. The first one is the default (also used outside a request).
pub const SUPPORTED: &[&str] = &["it", "en"];
/// Locale used when the request does not ask for a supported one, and outside requests.
pub const DEFAULT_LOCALE: &str = "it";

tokio::task_local! {
    static LOCALE: &'static str;
}

/// Locale of the current request; `it` outside a request scope (jobs, CLI, tests).
pub fn locale() -> &'static str {
    LOCALE.try_with(|l| *l).unwrap_or(DEFAULT_LOCALE)
}

/// Runs `fut` with `locale` as the request locale.
pub async fn scope<F: std::future::Future>(locale: &'static str, fut: F) -> F::Output {
    LOCALE.scope(locale, fut).await
}

/// Picks the best supported locale from an `Accept-Language` value. Honors q-values
/// (highest first, header order on ties, `q=0` excluded) and ignores the region
/// (`en-US` is `en`). No match: [`DEFAULT_LOCALE`].
pub fn parse_accept_language(header: &str) -> &'static str {
    let mut best: Option<(&'static str, u32)> = None;
    for part in header.split(',') {
        let mut it = part.split(';');
        let tag = it.next().unwrap_or("").trim();
        let mut q = 1000u32;
        for p in it {
            if let Some(v) = p.trim().strip_prefix("q=").or_else(|| p.trim().strip_prefix("Q=")) {
                q = v.trim().parse::<f32>().map(|f| (f.clamp(0.0, 1.0) * 1000.0).round() as u32).unwrap_or(0);
            }
        }
        if q == 0 {
            continue;
        }
        let primary = tag.split('-').next().unwrap_or("").to_ascii_lowercase();
        if let Some(found) = SUPPORTED.iter().find(|s| **s == primary)
            && best.is_none_or(|(_, bq)| q > bq)
        {
            best = Some((found, q));
        }
    }
    best.map_or(DEFAULT_LOCALE, |(l, _)| l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_q_values_and_regions() {
        assert_eq!(parse_accept_language("en-US,en;q=0.9"), "en");
        assert_eq!(parse_accept_language("it-IT,it;q=0.9,en;q=0.8"), "it");
        assert_eq!(parse_accept_language("fr;q=0.9, en;q=0.5"), "en");
        assert_eq!(parse_accept_language("en;q=0.5, it;q=0.8"), "it");
        assert_eq!(parse_accept_language("EN"), "en");
    }

    #[test]
    fn falls_back_to_default() {
        assert_eq!(parse_accept_language(""), "it");
        assert_eq!(parse_accept_language("fr"), "it");
        assert_eq!(parse_accept_language("*"), "it");
        assert_eq!(parse_accept_language("en;q=0"), "it");
        assert_eq!(parse_accept_language("en;q=abc, de"), "it");
    }

    #[tokio::test]
    async fn locale_is_scoped() {
        assert_eq!(locale(), "it");
        assert_eq!(scope("en", async { locale() }).await, "en");
        assert_eq!(locale(), "it");
    }
}
