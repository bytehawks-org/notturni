//! Federation between Notturni installations: instance signing keys, public instance document,
//! verification of remote instances and signed requests in both directions. It behaves the same in `solo` and `platform`; only the
//! declared kind and the accepted link types differ.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

mod admin;
pub mod admin_sections;
mod aggregate;
pub mod client;
mod directory_admin;
pub mod directory_client;
pub mod directory_format;
pub mod directory_replica;
pub mod fqdn;
mod handlers_impl;
mod hub;
pub mod inbound;
pub mod jobs;
pub mod keys;
pub mod links;
pub mod peers;
pub mod remote;
mod search;
mod signed;
pub mod spaces;
pub mod startup;
pub mod store;
pub mod wire;

pub mod handlers {
    //! Handlers of the `custom` routes in api.toml.
    pub use crate::admin::*;
    pub use crate::aggregate::federated_search;
    pub use crate::directory_admin::{admin_directory, replica_snapshot};
    pub use crate::handlers_impl::*;
    pub use crate::search::{search_shared_posts, shared_space_list};
    pub use crate::signed::*;
    pub use crate::spaces::{space_sharing, update_space_sharing};
}
