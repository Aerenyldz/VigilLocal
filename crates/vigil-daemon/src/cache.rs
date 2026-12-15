//! Bellek içi TTL'li LRU önbellek. Diske hiçbir şey yazılmaz.

use lru::LruCache;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct TtlCache<V: Clone> {
    inner: Mutex<LruCache<String, (Instant, V)>>,
    ttl: Duration,
}

impl<V: Clone> TtlCache<V> {
    pub fn new(cap: usize, ttl: Duration) -> Self {
        TtlCache { inner: Mutex::new(LruCache::new(NonZeroUsize::new(cap.max(1)).unwrap())), ttl }
    }

    pub fn get(&self, key: &str) -> Option<V> {
        let mut c = self.inner.lock().unwrap();
        match c.get(key) {
            Some((at, v)) if at.elapsed() < self.ttl => Some(v.clone()),
            Some(_) => {
                c.pop(key);
                None
            }
            None => None,
        }
    }

    pub fn insert(&self, key: String, value: V) {
        self.inner.lock().unwrap().put(key, (Instant::now(), value));
    }
}
