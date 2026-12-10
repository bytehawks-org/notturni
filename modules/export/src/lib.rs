//! Export of the contents of a Space as a ZIP archive.
//!
//! * `model` — formats, options and the contents handed to the writers;
//! * `formats` — writers of WordPress (WXR), Ghost (JSON), Drupal and Joomla (JSON with the field
//!   names of their exports) and generic CSV, JSON and XML files;
//! * `run` — one export in the worker, and the purge of the expired archives;
//! * `handlers_impl` / `jobs` — API and job consumers.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod formats;
mod handlers_impl;
pub mod jobs;
pub mod model;
pub mod personal_data;
pub mod run;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Subject of the job that runs an export.
pub const SUBJECT_RUN: &str = "export.run";
