//! Posts: drafts, review, publishing and scheduling, translations, tags, cited media and links,
//! permalinks. Fields and logic that belong to optional modules (category, publishing, notes, comments)
//! come from the extensions (`noct_core::EntityExtension`). Backups to storage and newsletter
//! notifications are consumers of the events published here.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod export;
mod handlers_impl;
mod out;
pub use noct_core::permalink;
pub mod personal_data;
pub mod preview;
pub mod protection;
pub mod rules;
mod seo;

pub mod handlers {
    //! Handlers of the `custom` routes of api.toml.
    pub use crate::export::export_blog;
    pub use crate::handlers_impl::*;
    pub use crate::seo::{crawl_directives, sitemap_entries, sitemap_page, space_sitemap};
}

pub use out::{PostRow, UNPROTECTED_SQL, VISIBLE_SQL, render, render_open};
pub use seo::{LISTABLE_BLOG, POST_INDEXABLE, portal_noindex};
