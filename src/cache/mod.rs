use async_trait::async_trait;
use serde_json::Value;

#[async_trait]
pub trait Cache: Send + Sync + 'static {
    async fn get(&self, key: &str) -> Option<Value>;
    async fn set(&self, key: &str, value: Value, _ttl_seconds: Option<u64>);
    async fn delete(&self, key: &str);
    async fn clear(&self);
}

// In-memory cache using moka
pub struct MemoryCache {
    inner: moka::future::Cache<String, serde_json::Value>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self { inner: moka::future::Cache::new(10_000) }
    }
}

#[async_trait]
impl Cache for MemoryCache {
    async fn get(&self, key: &str) -> Option<Value> {
        self.inner.get(key)
    }

    async fn set(&self, key: &str, value: Value, _ttl_seconds: Option<u64>) {
        let _ = self.inner.insert(key.to_string(), value);
    }

    async fn delete(&self, key: &str) {
        let _ = self.inner.invalidate(key);
    }

    async fn clear(&self) {
        let _ = self.inner.invalidate_all();
    }
}
