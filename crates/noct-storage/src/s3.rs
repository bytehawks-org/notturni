use crate::{Object, Storage, StorageError, validate_bucket, validate_key};
use async_trait::async_trait;
use aws_sdk_s3::{
    Client,
    config::{BehaviorVersion, Credentials, Region, RequestChecksumCalculation, ResponseChecksumValidation},
    error::DisplayErrorContext,
    presigning::PresigningConfig,
    primitives::ByteStream,
    types::{BucketLocationConstraint, CreateBucketConfiguration},
};
use bytes::Bytes;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct S3Config {
    /// Storage endpoint: never hard-coded in the code (Garage locally, S3/R2 in production).
    pub endpoint_url: Option<String>,
    pub region: Option<String>,
    /// Explicit credentials only if both are present; otherwise the default credential
    /// SDK default (AWS role, `AWS_*` variables, ...).
    pub access_key_id: Option<String>,
    pub secret_access_key: Option<String>,
    /// Base of the public URLs (`<base>/<bucket>/<key>`); without it, the endpoint is used.
    pub public_url: Option<String>,
}

pub struct S3Storage {
    client: Client,
    public_url: String,
    /// Effective region: outside AWS `us-east-1` it requires the `LocationConstraint` when creating buckets.
    region: String,
}

fn backend<E: std::error::Error + 'static>(e: E) -> StorageError {
    StorageError::Backend(DisplayErrorContext(e).to_string())
}

impl S3Storage {
    pub async fn new(cfg: &S3Config) -> Self {
        let mut loader = aws_config::defaults(BehaviorVersion::latest());
        // Self-hosted S3-compatible services still want a region: if it is missing, any region is enough
        if let Some(region) = cfg.region.clone().or_else(|| cfg.endpoint_url.is_some().then(|| "us-east-1".to_string()))
        {
            loader = loader.region(Region::new(region));
        }
        let shared = loader.load().await;
        let mut b = aws_sdk_s3::config::Builder::from(&shared)
            // Garage and the S3-compatible services do not resolve `bucket.host` in DNS
            .force_path_style(true)
            // The SDK default checksums are not accepted by all S3-compatible services
            .request_checksum_calculation(RequestChecksumCalculation::WhenRequired)
            .response_checksum_validation(ResponseChecksumValidation::WhenRequired);
        if let Some(endpoint) = &cfg.endpoint_url {
            b = b.endpoint_url(endpoint);
        }
        if let (Some(ak), Some(sk)) = (&cfg.access_key_id, &cfg.secret_access_key) {
            b = b.credentials_provider(Credentials::new(ak, sk, None, None, "noct"));
        }
        let public_url = cfg.public_url.clone().or_else(|| cfg.endpoint_url.clone()).unwrap_or_default();
        let config = b.build();
        let region = config.region().map(|r| r.to_string()).unwrap_or_else(|| "us-east-1".into());
        Self { client: Client::from_conf(config), public_url: public_url.trim_end_matches('/').to_string(), region }
    }
}

#[async_trait]
impl Storage for S3Storage {
    fn backend(&self) -> &'static str {
        "s3"
    }

    async fn ensure_bucket(&self, bucket: &str) -> Result<(), StorageError> {
        validate_bucket(bucket)?;
        if self.client.head_bucket().bucket(bucket).send().await.is_ok() {
            return Ok(());
        }
        let mut create = self.client.create_bucket().bucket(bucket);
        if self.region != "us-east-1" {
            create = create.create_bucket_configuration(
                CreateBucketConfiguration::builder()
                    .location_constraint(BucketLocationConstraint::from(self.region.as_str()))
                    .build(),
            );
        }
        match create.send().await {
            Ok(_) => Ok(()),
            Err(e) => {
                let already = e
                    .as_service_error()
                    .is_some_and(|s| s.is_bucket_already_owned_by_you() || s.is_bucket_already_exists());
                if already { Ok(()) } else { Err(backend(e)) }
            }
        }
    }

    async fn put(&self, bucket: &str, key: &str, data: Bytes, content_type: &str) -> Result<(), StorageError> {
        validate_bucket(bucket)?;
        validate_key(key)?;
        // Keys contain a fresh UUID and are never overwritten: the long cache is safe.
        // The audit bucket is private and never served, so the metadata has no effect there.
        // Objects written before this change keep their previous metadata.
        self.client
            .put_object()
            .bucket(bucket)
            .key(key)
            .content_type(content_type)
            .cache_control("public, max-age=31536000, immutable")
            .body(ByteStream::from(data))
            .send()
            .await
            .map(|_| ())
            .map_err(backend)
    }

    async fn get(&self, bucket: &str, key: &str) -> Result<Option<Object>, StorageError> {
        validate_bucket(bucket)?;
        validate_key(key)?;
        match self.client.get_object().bucket(bucket).key(key).send().await {
            Ok(out) => {
                let content_type = out.content_type().map(str::to_string);
                let data = out.body.collect().await.map_err(|e| StorageError::Backend(e.to_string()))?.into_bytes();
                Ok(Some(Object { data, content_type }))
            }
            Err(e) if e.as_service_error().is_some_and(|s| s.is_no_such_key()) => Ok(None),
            Err(e) => Err(backend(e)),
        }
    }

    async fn delete(&self, bucket: &str, key: &str) -> Result<(), StorageError> {
        validate_bucket(bucket)?;
        validate_key(key)?;
        self.client.delete_object().bucket(bucket).key(key).send().await.map(|_| ()).map_err(backend)
    }

    async fn list(&self, bucket: &str, prefix: &str) -> Result<Vec<String>, StorageError> {
        validate_bucket(bucket)?;
        let mut keys = Vec::new();
        let mut pages = self.client.list_objects_v2().bucket(bucket).prefix(prefix).into_paginator().send();
        while let Some(page) = pages.next().await {
            let page = page.map_err(backend)?;
            keys.extend(page.contents().iter().filter_map(|o| o.key().map(str::to_string)));
        }
        keys.sort();
        Ok(keys)
    }

    async fn presigned_get(&self, bucket: &str, key: &str, ttl: Duration) -> Result<Option<String>, StorageError> {
        validate_bucket(bucket)?;
        validate_key(key)?;
        let cfg = PresigningConfig::expires_in(ttl).map_err(|e| StorageError::Invalid(e.to_string()))?;
        let req = self.client.get_object().bucket(bucket).key(key).presigned(cfg).await.map_err(backend)?;
        Ok(Some(req.uri().to_string()))
    }

    fn public_url(&self, bucket: &str, key: &str) -> String {
        format!("{}/{bucket}/{key}", self.public_url)
    }

    async fn health(&self) -> Result<(), StorageError> {
        self.client.list_buckets().send().await.map(|_| ()).map_err(backend)
    }
}
