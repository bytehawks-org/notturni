//! Backups. Two distinct parts: the copy of the Markdown of each published post (fast, in the same
//! storage, as a fallback) and the infrastructure backup of the whole database and of all buckets to
//! an **external** S3 storage, which in production must be able to be another provider.

include!(concat!(env!("OUT_DIR"), "/module_gen.rs"));

pub mod events;
pub mod infra;
pub mod jobs;
