//! Personal domains verified with a TXT record in DNS (as on Bluesky).
//! - The user's domain gives the "bronze" seal (computed from the profile) and makes the profile
//!   reachable from the domain too; the username always stays resolvable.
//! - The domain of a Space ([`blog_domains`]) serves the Space: the frontend proxy routes it, the API
//!   accepts it as a CORS origin and, on Kubernetes, the worker job [`k8s`] creates its Ingress and
//!   TLS certificate.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod blog_domains;
pub mod dns;
pub mod extensions;
mod handlers_impl;
pub mod jobs;
pub mod k8s;
pub mod personal_data;
pub mod rules;
pub mod startup;

pub mod handlers {
    //! Handlers for the `custom` routes of api.toml.
    pub use crate::{
        blog_domains::{
            admin_delete_blog_domain, admin_list_blog_domains, delete_blog_domain, get_blog_domain,
            list_domain_mappings, set_blog_domain, verify_blog_domain,
        },
        handlers_impl::*,
    };
}
