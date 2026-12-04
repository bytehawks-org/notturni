//! Post: bozze, revisione, pubblicazione e pianificazione, traduzioni, tag, media e link
//! citati, permalink. Campi e logica che appartengono a moduli opzionali (categoria,
//! pubblicazione, note, commenti) arrivano dalle estensioni (`noct_core::EntityExtension`);
//! backup su storage e notifica alla newsletter sono consumer degli eventi pubblicati qui.

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod export;
mod handlers_impl;
mod out;
pub use noct_core::permalink;
pub mod personal_data;
pub mod rules;
mod seo;

pub mod handlers {
    //! Handler delle rotte `custom` di api.toml.
    pub use crate::export::export_blog;
    pub use crate::handlers_impl::*;
    pub use crate::seo::{crawl_directives, sitemap_entries, sitemap_page, space_sitemap};
}

pub use out::{PostRow, VISIBLE_SQL, render};
pub use seo::{LISTABLE_BLOG, POST_INDEXABLE, portal_noindex};
