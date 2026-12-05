//! Git synchronization: exports the texts of a Space to a branch of a remote repository.
//!
//! * `rules` — validation of URLs and branches, generation of the files (Markdown with front matter);
//! * `git` — runs the `git` binary with an isolated environment (HTTPS with token or SSH with a pinned key);
//! * `ssh` — deploy key and host key through OpenSSH;
//! * `sync` — one full run: collecting the contents, cloning the branch, commit, push;
//! * `handlers_impl` / `jobs` — configuration API and job consumers.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod git;
mod handlers_impl;
pub mod jobs;
pub mod personal_data;
pub mod rules;
mod scratch;
mod ssh;
pub mod sync;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Subject of the job that runs a synchronization.
pub const SUBJECT_RUN: &str = "git_sync.run";
