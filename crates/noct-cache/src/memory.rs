use crate::{Cache, CacheError, LockToken, WindowHit};
use async_trait::async_trait;
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Entries above which expired ones are swept on the next access.
const SWEEP_AT: usize = 10_000;
/// Bytes of stored values (key + value) the process keeps. Past it, expired values go first, then the values
/// closest to expiry. Locks are never evicted (and, being tiny, are stored even past the limit). Keeps a process without Redis from growing without bound when
/// a caller (federated search pages, for example) stores large values.
const MAX_VALUE_BYTES: usize = 64 * 1024 * 1024;

enum Entry {
    Counter { start: Instant, window: Duration, count: u64 },
    Value { value: String, expires: Option<Instant> },
}

fn size(key: &str, e: &Entry) -> usize {
    match e {
        Entry::Value { value, .. } => key.len() + value.len(),
        Entry::Counter { .. } => 0,
    }
}

fn live(e: &Entry, now: Instant) -> bool {
    match e {
        Entry::Counter { start, window, .. } => now.duration_since(*start) < *window,
        Entry::Value { expires, .. } => expires.is_none_or(|t| t > now),
    }
}

#[derive(Default)]
struct Inner {
    map: HashMap<String, Entry>,
    value_bytes: usize,
}

impl Inner {
    fn insert(&mut self, key: String, entry: Entry) {
        self.value_bytes += size(&key, &entry);
        if let Some(old) = self.map.insert(key.clone(), entry) {
            self.value_bytes -= size(&key, &old);
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(old) = self.map.remove(key) {
            self.value_bytes -= size(key, &old);
        }
    }

    fn sweep(&mut self, now: Instant) {
        self.map.retain(|k, e| {
            live(e, now) || {
                self.value_bytes -= size(k, e);
                false
            }
        });
    }

    /// Makes room for `incoming` bytes; `false` when even an empty cache could not hold them.
    fn make_room(&mut self, incoming: usize, limit: usize, now: Instant) -> bool {
        if incoming > limit {
            return false;
        }
        if self.value_bytes + incoming <= limit {
            return true;
        }
        self.sweep(now);
        if self.value_bytes + incoming <= limit {
            return true;
        }
        let mut victims: Vec<(Option<Instant>, String)> = self
            .map
            .iter()
            .filter(|(k, e)| matches!(e, Entry::Value { .. }) && !k.starts_with("lock:"))
            .map(|(k, e)| match e {
                Entry::Value { expires, .. } => (*expires, k.clone()),
                Entry::Counter { .. } => unreachable!(),
            })
            .collect();
        // no expiry sorts last: those are kept longest
        victims.sort_by_key(|(exp, _)| (exp.is_none(), *exp));
        for (_, k) in victims {
            if self.value_bytes + incoming <= limit {
                break;
            }
            self.remove(&k);
        }
        self.value_bytes + incoming <= limit
    }
}

pub struct MemoryCache {
    inner: Mutex<Inner>,
    max_value_bytes: usize,
}

impl Default for MemoryCache {
    fn default() -> Self {
        Self::with_limit(MAX_VALUE_BYTES)
    }
}

impl MemoryCache {
    /// A cache that keeps at most `max_value_bytes` of values (see [`MAX_VALUE_BYTES`]).
    pub fn with_limit(max_value_bytes: usize) -> Self {
        Self { inner: Mutex::new(Inner::default()), max_value_bytes }
    }

    fn with<R>(&self, f: impl FnOnce(&mut Inner, Instant) -> R) -> R {
        let now = Instant::now();
        let mut inner = self.inner.lock().expect("lock avvelenato");
        if inner.map.len() > SWEEP_AT {
            inner.sweep(now);
        }
        f(&mut inner, now)
    }

    /// Bytes of values currently held (tests and diagnostics).
    pub fn value_bytes(&self) -> usize {
        self.inner.lock().expect("lock avvelenato").value_bytes
    }
}

#[async_trait]
impl Cache for MemoryCache {
    fn backend(&self) -> &'static str {
        "memory"
    }

    async fn incr_window(&self, key: &str, window: Duration) -> Result<WindowHit, CacheError> {
        Ok(self.with(|inner, now| {
            let fresh = !matches!(
                inner.map.get(key),
                Some(Entry::Counter { start, window, .. }) if now.duration_since(*start) < *window
            );
            if fresh {
                inner.insert(key.to_string(), Entry::Counter { start: now, window, count: 0 });
            }
            let Some(Entry::Counter { start, count, .. }) = inner.map.get_mut(key) else { unreachable!() };
            *count += 1;
            WindowHit { count: *count, remaining: window.saturating_sub(now.duration_since(*start)) }
        }))
    }

    async fn get(&self, key: &str) -> Result<Option<String>, CacheError> {
        Ok(self.with(|inner, now| match inner.map.get(key) {
            Some(Entry::Value { value, expires }) if expires.is_none_or(|t| t > now) => Some(value.clone()),
            _ => None,
        }))
    }

    async fn set(&self, key: &str, value: &str, ttl: Option<Duration>) -> Result<(), CacheError> {
        let limit = self.max_value_bytes;
        self.with(|inner, now| {
            // the old value of the key is replaced: its bytes do not count against the new one
            inner.remove(key);
            if !inner.make_room(key.len() + value.len(), limit, now) {
                return Err(CacheError::Backend(format!("valore troppo grande per la cache in memoria ({key})")));
            }
            inner.insert(key.to_string(), Entry::Value { value: value.to_string(), expires: ttl.map(|t| now + t) });
            Ok(())
        })
    }

    async fn delete(&self, key: &str) -> Result<(), CacheError> {
        self.with(|inner, _| inner.remove(key));
        Ok(())
    }

    async fn try_lock(&self, key: &str, ttl: Duration) -> Result<Option<LockToken>, CacheError> {
        let token = uuid::Uuid::new_v4().to_string();
        Ok(self.with(|inner, now| {
            let key = format!("lock:{key}");
            let held =
                matches!(inner.map.get(&key), Some(Entry::Value { expires, .. }) if expires.is_none_or(|t| t > now));
            if held {
                return None;
            }
            inner.insert(key, Entry::Value { value: token.clone(), expires: Some(now + ttl) });
            Some(LockToken(token))
        }))
    }

    async fn unlock(&self, key: &str, token: &LockToken) -> Result<bool, CacheError> {
        Ok(self.with(|inner, now| {
            let key = format!("lock:{key}");
            match inner.map.get(&key) {
                Some(Entry::Value { value, expires }) if *value == token.0 && expires.is_none_or(|t| t > now) => {
                    inner.remove(&key);
                    true
                }
                _ => false,
            }
        }))
    }

    async fn health(&self) -> Result<(), CacheError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn values_stay_under_the_byte_limit_evicting_the_closest_expiry_first() {
        let c = MemoryCache::with_limit(150);
        c.set("a", &"x".repeat(39), Some(Duration::from_secs(10))).await.unwrap();
        c.set("b", &"y".repeat(39), Some(Duration::from_secs(1000))).await.unwrap();
        let lock = c.try_lock("job", Duration::from_secs(5)).await.unwrap().unwrap();
        assert_eq!(c.value_bytes(), 80 + "lock:job".len() + lock.0.len());
        // "a" expires first: it goes to make room, "b" and the lock stay
        c.set("c", &"z".repeat(39), None).await.unwrap();
        assert_eq!(c.get("a").await.unwrap(), None);
        assert!(c.get("b").await.unwrap().is_some() && c.get("c").await.unwrap().is_some());
        assert!(c.unlock("job", &lock).await.unwrap());
        assert!(c.value_bytes() <= 150);
        // a value larger than the whole cache is refused, nothing else is lost
        assert!(c.set("big", &"w".repeat(200), None).await.is_err());
        assert!(c.get("b").await.unwrap().is_some());
        // replacing a key reuses its bytes; deleting gives them back
        c.set("b", "short", None).await.unwrap();
        c.delete("b").await.unwrap();
        c.delete("c").await.unwrap();
        assert_eq!(c.value_bytes(), 0);
    }
}
