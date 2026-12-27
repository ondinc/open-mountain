use std::io::Write;
use std::num::NonZeroUsize;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use bytes::Bytes;
use dashmap::DashMap;
use flate2::write::GzEncoder;
use flate2::Compression;
use lru::LruCache;
use sha1::{Digest, Sha1};

#[derive(Clone)]
pub struct CachedEntry {
    pub body: Bytes,
    pub gzip: Bytes,
    pub etag: String,
    pub content_type: &'static str,
    pub created_at: Instant,
}

struct CacheInner {
    version: u64,
    lru: LruCache<String, Arc<CachedEntry>>,
}

#[derive(Clone)]
pub struct SnapshotCache {
    inner: Arc<RwLock<CacheInner>>,
    ttl: Duration,
}

impl SnapshotCache {
    pub fn new(max_entries: usize, ttl: Duration) -> Self {
        let cap = NonZeroUsize::new(max_entries.max(1)).unwrap();
        Self {
            inner: Arc::new(RwLock::new(CacheInner {
                version: 1,
                lru: LruCache::new(cap),
            })),
            ttl,
        }
    }

    pub fn version(&self) -> u64 {
        self.inner.read().map(|g| g.version).unwrap_or(0)
    }

    pub fn invalidate_all(&self) {
        if let Ok(mut g) = self.inner.write() {
            g.version = g.version.wrapping_add(1);
            g.lru.clear();
        }
    }

    pub fn get(&self, key: &str) -> Option<Arc<CachedEntry>> {
        let mut g = self.inner.write().ok()?;
        let full_key = format!("v{}:{key}", g.version);
        if let Some(entry) = g.lru.get(&full_key) {
            if entry.created_at.elapsed() <= self.ttl {
                return Some(Arc::clone(entry));
            }
            g.lru.pop(&full_key);
        }
        None
    }

    pub fn set(&self, key: &str, body_text: String, content_type: &'static str) -> Arc<CachedEntry> {
        self.set_bytes(key, body_text.into_bytes(), content_type)
    }

    pub fn set_bytes(&self, key: &str, body_bytes: Vec<u8>, content_type: &'static str) -> Arc<CachedEntry> {
        let gzip_bytes = if content_type == "image/png" {
            Vec::new()
        } else {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            let _ = encoder.write_all(&body_bytes);
            encoder.finish().unwrap_or_default()
        };

        let mut hasher = Sha1::new();
        hasher.update(&body_bytes);
        let digest = hex::encode(hasher.finalize());
        let etag = format!("\"{}\"", &digest[..16]);

        let entry = Arc::new(CachedEntry {
            body: Bytes::from(body_bytes),
            gzip: Bytes::from(gzip_bytes),
            etag,
            content_type,
            created_at: Instant::now(),
        });

        if let Ok(mut g) = self.inner.write() {
            let full_key = format!("v{}:{key}", g.version);
            g.lru.put(full_key, Arc::clone(&entry));
        }

        entry
    }
}

pub fn client_accepts_gzip(headers: &HeaderMap) -> bool {
    headers
        .get(axum::http::header::ACCEPT_ENCODING)
        .and_then(|v| v.to_str().ok())
        .map(|s| {
            s.split(',')
                .any(|part| part.split(';').next().unwrap_or("").trim().eq_ignore_ascii_case("gzip"))
        })
        .unwrap_or(false)
}

pub fn etag_matches(headers: &HeaderMap, etag: &str) -> bool {
    let Some(inm) = headers
        .get(axum::http::header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let trimmed = inm.trim();
    if trimmed == "*" {
        return true;
    }
    trimmed
        .split(',')
        .map(|part| part.trim().trim_start_matches("W/"))
        .any(|candidate| candidate == etag)
}

#[derive(Clone)]
pub struct MemoryRateLimiter {
    limit: u32,
    window: Duration,
    buckets: Arc<DashMap<String, (u32, Instant)>>,
}

impl MemoryRateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            limit,
            window,
            buckets: Arc::new(DashMap::new()),
        }
    }

    pub fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        if self.buckets.len() > 5000 {
            self.buckets.retain(|_, (_, reset_at)| *reset_at > now);
        }
        let mut entry = self
            .buckets
            .entry(key.to_string())
            .or_insert((0, now + self.window));
        if entry.1 <= now {
            *entry = (1, now + self.window);
            return true;
        }
        if entry.0 >= self.limit {
            return false;
        }
        entry.0 += 1;
        true
    }
}
