//! Object storage behind a trait, with two interchangeable implementations:
//! S3-compatible (Garage, AWS, R2: endpoint always configurable) and local filesystem
//! (`solo` installations).

mod local;
mod s3;

pub use local::LocalStorage;
pub use s3::{S3Config, S3Storage};

use async_trait::async_trait;
pub use bytes::Bytes;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("chiave o bucket non valido: {0}")]
    Invalid(String),
    #[error("errore dello storage: {0}")]
    Backend(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub data: Bytes,
    /// Known with S3; the local backend does not store it (it is derived from the extension).
    pub content_type: Option<String>,
}

#[async_trait]
pub trait Storage: Send + Sync {
    fn backend(&self) -> &'static str;
    /// Creates the bucket if missing (idempotent).
    async fn ensure_bucket(&self, bucket: &str) -> Result<(), StorageError>;
    async fn put(&self, bucket: &str, key: &str, data: Bytes, content_type: &str) -> Result<(), StorageError>;
    async fn get(&self, bucket: &str, key: &str) -> Result<Option<Object>, StorageError>;
    /// Idempotent: deleting what does not exist is not an error.
    async fn delete(&self, bucket: &str, key: &str) -> Result<(), StorageError>;
    async fn list(&self, bucket: &str, prefix: &str) -> Result<Vec<String>, StorageError>;
    /// Temporary signed URL to read a private object; `None` if the
    /// backend does not support it (local).
    async fn presigned_get(&self, bucket: &str, key: &str, ttl: Duration) -> Result<Option<String>, StorageError>;
    /// Stable public URL (for publicly served buckets).
    fn public_url(&self, bucket: &str, key: &str) -> String;
    async fn health(&self) -> Result<(), StorageError>;
}

pub(crate) fn validate_bucket(bucket: &str) -> Result<(), StorageError> {
    let ok = (3..=63).contains(&bucket.len())
        && bucket.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        && bucket.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && !bucket.contains("..");
    if ok { Ok(()) } else { Err(StorageError::Invalid(format!("bucket `{bucket}`"))) }
}

/// Relative keys without path tricks: valid in the same way for
/// all backends, so switching from one to another does not change the semantics.
pub(crate) fn validate_key(key: &str) -> Result<(), StorageError> {
    let bad = key.is_empty()
        || key.len() > 1024
        || key.starts_with('/')
        || key.ends_with('/')
        || key.contains('\\')
        || key.contains('\0')
        || key.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..");
    if bad { Err(StorageError::Invalid(format!("key `{key}`"))) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_cannot_escape_or_be_ambiguous() {
        for ok in ["a", "a/b.png", "post/2026/x-y_z.webp"] {
            assert!(validate_key(ok).is_ok(), "{ok}");
        }
        for bad in ["", "/a", "a/", "a//b", "../a", "a/../b", "a/./b", "a\\b", "a\0b", &"x".repeat(1025)] {
            assert!(validate_key(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn bucket_names_follow_s3_rules() {
        assert!(validate_bucket("notturni-content").is_ok());
        assert!(validate_bucket("av").is_err());
        assert!(validate_bucket("Avatars").is_err());
        assert!(validate_bucket("-abc").is_err());
        assert!(validate_bucket("a..b").is_err());
    }
}
