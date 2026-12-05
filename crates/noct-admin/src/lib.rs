//! Platform administration. The crate knows no optional module: the counters and settings that
//! belong to a module (anonymous comments, SSO providers, interests...) are declared by the module
//! itself with [`noct_core::AdminSection`].

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod audit_log;
mod blogs;
mod config;
mod handlers_impl;
mod modules;
mod overview;
mod settings;
mod site_texts;
mod step_up;
mod users;

pub mod handlers {
    //! Handlers of the `custom` routes of api.toml.
    pub use crate::handlers_impl::*;
}

/// Roles that administer the platform.
pub const ADMIN_ROLES: &[&str] = &["super_admin", "amministratore"];
