//! Cache and coordination primitives (fixed-window counters for rate limiting,
//! distributed locks, keys with expiry) behind a trait. Redis for several
//! replicas, memory for a single process (`solo` installations, tests).

mod memory;
mod redis_cache;

pub use memory::MemoryCache;
pub use redis_cache::RedisCache;

use async_trait::async_trait;
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("errore della cache: {0}")]
    Backend(String),
}

/// Counter of a fixed window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowHit {
    /// Requests seen in the window, this one included.
    pub count: u64,
    /// Time left before the window resets.
    pub remaining: Duration,
}

/// Proof of ownership of a lock: needed to release it without touching others' locks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockToken(pub String);

#[async_trait]
pub trait Cache: Send + Sync {
    fn backend(&self) -> &'static str;

    /// Increments the counter `key`; the window starts at the first increment and lasts `window`.
    async fn incr_window(&self, key: &str, window: Duration) -> Result<WindowHit, CacheError>;

    async fn get(&self, key: &str) -> Result<Option<String>, CacheError>;
    async fn set(&self, key: &str, value: &str, ttl: Option<Duration>) -> Result<(), CacheError>;
    async fn delete(&self, key: &str) -> Result<(), CacheError>;

    /// Acquires the lock `key` for at most `ttl` (expires by itself if the process dies).
    /// `None` if another holder already has it.
    async fn try_lock(&self, key: &str, ttl: Duration) -> Result<Option<LockToken>, CacheError>;
    /// Releases the lock only if it is still ours; `false` if it expired or belongs to others.
    async fn unlock(&self, key: &str, token: &LockToken) -> Result<bool, CacheError>;

    async fn health(&self) -> Result<(), CacheError>;
}

/// Common key prefix, to coexist with other applications on the same Redis.
pub(crate) const NAMESPACE: &str = "noct:";
