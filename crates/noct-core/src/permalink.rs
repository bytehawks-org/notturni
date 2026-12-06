//! Permalinks of posts and subpages: `/<blog-slug>/<post-slug>`, and `/post/<post-slug>`
//! for the primary blog in `solo` mode. Shared by the module crates that do not depend on
//! `noct-posts`.

use crate::{ApiError, AppState};

/// Pure permalink. `primary` is the slug of the primary blog (`solo` mode only).
pub fn permalink_for(blog_slug: &str, post_slug: &str, primary: Option<&str>, solo: bool) -> String {
    if solo && primary == Some(blog_slug) { format!("/post/{post_slug}") } else { format!("/{blog_slug}/{post_slug}") }
}

/// Path of a resource in the space of a blog. `suffix` is empty or starts with `/`.
/// In the primary blog in `solo` mode the space is the root of the site.
pub fn space_path_for(blog_slug: &str, suffix: &str, primary: Option<&str>, solo: bool) -> String {
    if solo && primary == Some(blog_slug) {
        if suffix.is_empty() { "/".to_string() } else { suffix.to_string() }
    } else {
        format!("/{blog_slug}{suffix}")
    }
}

/// Context loaded once per response: avoids one query per post.
#[derive(Debug, Clone, Default)]
pub struct Permalinks {
    solo: bool,
    primary: Option<String>,
}

impl Permalinks {
    /// In platform mode it does not read the database: the behavior is unchanged.
    pub async fn load(st: &AppState) -> Result<Self, ApiError> {
        if !st.is_solo() {
            return Ok(Self::default());
        }
        let primary: Option<Option<String>> = sqlx::query_scalar(
            "SELECT b.slug FROM platform_config p JOIN blogs b ON b.id = p.primary_blog_id WHERE p.id = 1",
        )
        .fetch_optional(&st.db)
        .await?;
        Ok(Self { solo: true, primary: primary.flatten() })
    }

    /// Slug of the primary blog, `solo` mode only (otherwise `None`).
    pub fn primary_slug(&self) -> Option<&str> {
        if self.solo { self.primary.as_deref() } else { None }
    }

    pub fn of(&self, blog_slug: &str, post_slug: &str) -> String {
        permalink_for(blog_slug, post_slug, self.primary.as_deref(), self.solo)
    }

    /// Path of a subpage (`suffix` empty or starting with `/`) in the space of the blog.
    pub fn space(&self, blog_slug: &str, suffix: &str) -> String {
        space_path_for(blog_slug, suffix, self.primary.as_deref(), self.solo)
    }
}

#[cfg(test)]
mod tests {
    use super::{Permalinks, permalink_for, space_path_for};

    #[test]
    fn primary_blog_uses_post_prefix_only_in_solo() {
        assert_eq!(permalink_for("anna", "ciao", Some("anna"), true), "/post/ciao");
        assert_eq!(permalink_for("anna", "ciao", Some("anna"), false), "/anna/ciao");
        assert_eq!(permalink_for("diario", "ciao", Some("anna"), true), "/diario/ciao");
        assert_eq!(permalink_for("diario", "ciao", None, true), "/diario/ciao");
    }

    #[test]
    fn primary_space_in_solo_maps_to_root() {
        assert_eq!(space_path_for("anna", "", Some("anna"), true), "/");
        assert_eq!(space_path_for("anna", "/pagina/x", Some("anna"), true), "/pagina/x");
        assert_eq!(space_path_for("diario", "", Some("anna"), true), "/diario");
        assert_eq!(space_path_for("diario", "/pagina/x", Some("anna"), true), "/diario/pagina/x");
    }

    #[test]
    fn platform_space_ignores_primary() {
        assert_eq!(space_path_for("anna", "", Some("anna"), false), "/anna");
        assert_eq!(space_path_for("anna", "/pagina/x", Some("anna"), false), "/anna/pagina/x");
    }

    #[test]
    fn permalinks_space_uses_loaded_context() {
        let solo = Permalinks { solo: true, primary: Some("anna".into()) };
        assert_eq!(solo.space("anna", ""), "/");
        assert_eq!(solo.space("anna", "/pagina/x"), "/pagina/x");
        assert_eq!(solo.space("diario", "/pagina/x"), "/diario/pagina/x");
        let platform = Permalinks { solo: false, primary: Some("anna".into()) };
        assert_eq!(platform.space("anna", ""), "/anna");
    }
}
