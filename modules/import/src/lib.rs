//! Import of contents into a Space from other platforms and from generic files.
//!
//! * `model` — formats, options, field mapping, items;
//! * `parse` — readers of WordPress (WXR), Ghost (JSON) and generic CSV, JSON and XML files (Drupal and
//!   Joomla are presets of the generic readers);
//! * `convert` — dates, statuses, languages, tags, HTML to Markdown;
//! * `run` — one import in the worker: images, posts, counters, resume;
//! * `handlers_impl` / `jobs` — API and job consumer.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod convert;
mod handlers_impl;
pub mod jobs;
pub mod model;
pub mod parse;
pub mod personal_data;
pub mod run;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Subject of the job that runs an import.
pub const SUBJECT_RUN: &str = "import.run";
