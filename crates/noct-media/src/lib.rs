//! Immagini dei blog: upload per l'editor con libreria media, copertina e favicon.

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod edit;
mod handlers_impl;
pub mod metadata;
pub mod upload;
mod usage;
pub mod variants;

pub mod handlers {
    //! Handler delle rotte `custom` di api.toml.
    pub use crate::handlers_impl::*;
}
