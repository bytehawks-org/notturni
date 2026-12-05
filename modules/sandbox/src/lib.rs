//! Reference module: exercises all the features of the declarative system
//! (CRUD generato, PATCH tri-stato, enum, rate limit, configurazione, handler
//! `custom`, events via outbox, jobs). It serves as a model for new modules and as a
//! test bench for the codegen; it is not part of the product features.

rust_i18n::i18n!("locales", fallback = "it");

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod events;
pub mod extensions;
pub mod handlers;
pub mod jobs;
