//! Directory authority: platform instances register with signed requests, the authority verifies
//! them and publishes a signed snapshot. The format of the snapshot is in
//! [`noct_federation::directory_format`].
//!
//! The directory serves discovery only, never trust. It works in `platform` mode only: in `solo`
//! mode every route answers 404 and every job does nothing (see [`active`]).

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod domain;
mod handlers_impl;
pub mod jobs;
pub mod snapshot;
pub mod startup;
pub mod store;
pub mod takeover;

pub mod handlers {
    //! Handlers of the `custom` routes in api.toml.
    pub use crate::handlers_impl::*;
}

/// `true` if this instance can act as authority now.
pub fn active(st: &noct_core::AppState) -> bool {
    !st.is_solo()
}
