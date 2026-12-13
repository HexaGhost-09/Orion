//! Basic HTTP response caching architecture.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::http::Response;

/// Cached HTTP response entry with freshness metadata.
#[derive(Debug, Clone)]
pub struct CacheEntry {
    /// Cached response payload.
    pub response: Response,
    /// Timestamp when the entry was stored.
    pub stored_at: Instant,
    /// Explicit `max-age` freshness lifetime, if provided.
    pub max_age: Option<Duration>,
}

impl CacheEntry {
    /// Returns `true` if this entry is still fresh at `now`.
    #[must_use]
    pub fn is_fresh(&self, now: Instant) -> bool {
        let Some(max_age) = self.max_age else {
            return false;
        };
        now.saturating_duration_since(self.stored_at) < max_age
    }
}

/// Abstract response cache interface.
pub trait ResponseCache: Send + Sync {
    /// Looks up a fresh cached response for `url_key`.
    fn get_fresh(&self, url_key: &str) -> Option<Response>;

    /// Stores a cacheable response for `url_key`.
    fn put(&self, url_key: &str, response: &Response);

    /// Removes all cached entries.
    fn clear(&self);
}

/// Thread-safe in-memory [`ResponseCache`] honoring basic `Cache-Control` directives.
#[derive(Debug, Default)]
pub struct MemoryCache {
    entries: Mutex<HashMap<String, CacheEntry>>,
}

impl MemoryCache {
    /// Creates an empty [`MemoryCache`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl ResponseCache for MemoryCache {
    fn get_fresh(&self, url_key: &str) -> Option<Response> {
        let mut guard = self.entries.lock().ok()?;
        let now = Instant::now();
        if let Some(entry) = guard.get(url_key) {
            if entry.is_fresh(now) {
                let mut resp = entry.response.clone();
                resp.from_cache = true;
                return Some(resp);
            }
            guard.remove(url_key);
        }
        None
    }

    fn put(&self, url_key: &str, response: &Response) {
        if response.status != 200 {
            return;
        }
        let Some(max_age) = parse_cache_control_max_age(response) else {
            return;
        };
        if let Ok(mut guard) = self.entries.lock() {
            guard.insert(
                url_key.to_owned(),
                CacheEntry {
                    response: response.clone(),
                    stored_at: Instant::now(),
                    max_age: Some(max_age),
                },
            );
        }
    }

    fn clear(&self) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.clear();
        }
    }
}

fn parse_cache_control_max_age(response: &Response) -> Option<Duration> {
    let header = response.header("cache-control")?;
    let mut max_age: Option<Duration> = None;

    for directive in header.split(',') {
        let d = directive.trim().to_ascii_lowercase();
        if d == "no-store" || d == "no-cache" {
            return None;
        }
        if let Some(secs_str) = d.strip_prefix("max-age=") {
            if let Ok(secs) = secs_str.trim().parse::<u64>() {
                if secs == 0 {
                    return None;
                }
                max_age = Some(Duration::from_secs(secs));
            }
        }
    }

    max_age
}
