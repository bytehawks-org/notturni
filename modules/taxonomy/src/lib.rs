//! Per-blog categories of posts. The `category_id` field of post create/update/translation and
//! the `category` of the response come from the `posts` extension (`extensions.rs`).

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod extensions;

pub mod admin_sections;
