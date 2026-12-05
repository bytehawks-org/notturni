use crate::{
    Config,
    config::{StorageBackend, StorageConfig},
};
use noct_bus::{Bus, MemoryBus, NatsBus};
use noct_cache::{Cache, MemoryCache, RedisCache};
use noct_http::{Moderation, Revalidator};
use noct_mail::{Mailer, MemoryMailer, NotConfiguredMailer, SmtpConfig, SmtpMailer};
use noct_storage::{LocalStorage, S3Config, S3Storage, Storage};
use std::{path::PathBuf, sync::Arc};

/// The infrastructure services, chosen by the configuration. Modules see them
/// only through the traits: changing a backend does not touch their code.
#[derive(Clone)]
pub struct Services {
    pub storage: Arc<dyn Storage>,
    pub cache: Arc<dyn Cache>,
    pub bus: Arc<dyn Bus>,
    pub mailer: Arc<dyn Mailer>,
    /// Frontend cache invalidation (fail open).
    pub revalidate: Revalidator,
    /// Automatic image classification (fail open).
    pub moderation: Moderation,
}

impl Services {
    pub async fn connect(cfg: &Config) -> Result<Services, String> {
        let storage = Self::build_storage(&cfg.storage).await?;
        Self::connect_with_storage(cfg, storage).await
    }

    /// The storage of `cfg`, ready to use (buckets present).
    pub async fn build_storage(cfg: &StorageConfig) -> Result<Arc<dyn Storage>, String> {
        let storage: Arc<dyn Storage> = match cfg.backend {
            StorageBackend::Local => Arc::new(LocalStorage::new(&cfg.local_base_path, &cfg.local_public_url)),
            StorageBackend::S3 => Arc::new(S3Storage::new(&cfg.s3).await),
        };
        for bucket in [&cfg.bucket_avatars, &cfg.bucket_content, &cfg.bucket_audit] {
            storage.ensure_bucket(bucket).await.map_err(|e| format!("storage ({}): {e}", storage.backend()))?;
        }
        Ok(storage)
    }

    /// The mailer for `smtp`; it does not open connections. `None` gives a mailer that rejects every send.
    pub fn build_mailer(smtp: Option<&SmtpConfig>) -> Result<Arc<dyn Mailer>, String> {
        Ok(match smtp {
            Some(smtp) => Arc::new(SmtpMailer::new(smtp).map_err(|e| format!("SMTP: {e}"))?),
            None => Arc::new(NotConfiguredMailer),
        })
    }

    /// Like [`connect`](Self::connect), with a storage already built by [`build_storage`](Self::build_storage).
    pub async fn connect_with_storage(cfg: &Config, storage: Arc<dyn Storage>) -> Result<Services, String> {
        let cache: Arc<dyn Cache> = match &cfg.redis_url {
            Some(url) => Arc::new(RedisCache::connect(url).await.map_err(|e| format!("Redis: {e}"))?),
            None => {
                tracing::warn!(
                    "NOCT_REDIS_URL/NOCT_REDIS_HOST non impostato: rate limit e lock in memoria (un solo processo)"
                );
                Arc::new(MemoryCache::default())
            }
        };
        let bus: Arc<dyn Bus> = match &cfg.nats_url {
            Some(url) => Arc::new(NatsBus::connect(url, &cfg.nats_prefix).await.map_err(|e| format!("NATS: {e}"))?),
            None => {
                tracing::warn!("NOCT_NATS_URL non impostato: bus in memoria (un solo processo, nessuna persistenza)");
                Arc::new(MemoryBus::default())
            }
        };
        let mailer = Self::build_mailer(cfg.smtp.as_ref())?;
        Ok(Services {
            storage,
            cache,
            bus,
            mailer,
            revalidate: Revalidator::new(cfg.frontend_revalidate_url.clone(), cfg.revalidate_secret.clone()),
            moderation: Moderation::new(cfg.moderation_service_url.clone()),
        })
    }

    /// Everything in memory or on a local directory, with an inspectable mailer: for tests.
    pub fn in_memory(storage_dir: impl Into<PathBuf>) -> (Services, Arc<MemoryMailer>) {
        let mailer = Arc::new(MemoryMailer::default());
        let services = Services {
            storage: Arc::new(LocalStorage::new(storage_dir, "http://localhost:8000/storage")),
            cache: Arc::new(MemoryCache::default()),
            bus: Arc::new(MemoryBus::default()),
            mailer: mailer.clone(),
            revalidate: Revalidator::disabled(),
            moderation: Moderation::disabled(),
        };
        (services, mailer)
    }

    /// Status of each service, for `/health/ready`: (name, backend, result).
    pub async fn check(&self) -> Vec<(&'static str, &'static str, Result<(), String>)> {
        vec![
            ("storage", self.storage.backend(), self.storage.health().await.map_err(|e| e.to_string())),
            ("cache", self.cache.backend(), self.cache.health().await.map_err(|e| e.to_string())),
            ("bus", self.bus.backend(), self.bus.health().await.map_err(|e| e.to_string())),
        ]
    }
}

/// `true` if the two configurations describe the same storage. The destructuring is exhaustive: a
/// new field does not compile until it is compared here.
pub fn same_storage(a: &StorageConfig, b: &StorageConfig) -> bool {
    fn parts(c: &StorageConfig) -> impl PartialEq + '_ {
        let StorageConfig {
            backend,
            s3,
            local_base_path,
            local_public_url,
            bucket_avatars,
            bucket_content,
            bucket_audit,
        } = c;
        let S3Config { endpoint_url, region, access_key_id, secret_access_key, public_url } = s3;
        (
            (backend, local_base_path, local_public_url),
            (endpoint_url, region, access_key_id, secret_access_key, public_url),
            (bucket_avatars, bucket_content, bucket_audit),
        )
    }
    parts(a) == parts(b)
}

/// Like [`same_storage`], for SMTP.
pub fn same_smtp(a: Option<&SmtpConfig>, b: Option<&SmtpConfig>) -> bool {
    fn parts(c: &SmtpConfig) -> impl PartialEq + '_ {
        let SmtpConfig { host, port, user, password, security, connect_addr, from } = c;
        (host, port, user, password, security, connect_addr, from)
    }
    a.map(parts) == b.map(parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use noct_mail::SmtpSecurity;

    #[test]
    fn a_change_in_any_group_is_detected() {
        let base = Config::minimal("x").storage;
        assert!(same_storage(&base, &base.clone()));
        let mut rotated = base.clone();
        rotated.s3.secret_access_key = Some("synthetic-rotated".into());
        assert!(!same_storage(&base, &rotated));
        let mut moved = base.clone();
        moved.bucket_audit = "other".into();
        assert!(!same_storage(&base, &moved));

        let smtp = SmtpConfig {
            host: "smtp.example.com".into(),
            port: 25,
            user: None,
            password: None,
            security: SmtpSecurity::None,
            connect_addr: None,
            from: "a@example.com".into(),
        };
        assert!(same_smtp(None, None) && same_smtp(Some(&smtp), Some(&smtp.clone())));
        assert!(!same_smtp(Some(&smtp), None));
        let rotated = SmtpConfig { password: Some("synthetic-rotated".into()), ..smtp.clone() };
        assert!(!same_smtp(Some(&smtp), Some(&rotated)));
    }
}
