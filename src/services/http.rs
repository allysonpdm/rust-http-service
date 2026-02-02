use crate::cache::Cache;
use crate::db::{insert_http_log, is_blocked, block_domain, NewHttpRequestLog, init_pool, DatabasePool};
use reqwest::Client;
use serde_json::Value;
use chrono::TimeZone;
use std::sync::Arc;
use url::Url;
use std::time::{Duration, Instant};
use serde_json::json;

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub json: Option<Value>,
}

#[derive(Clone)]
pub struct ServiceConfig {
    pub logging_enabled: bool,
    pub rate_limit_enabled: bool,
    pub timeout: Option<Duration>,
    pub cache: Option<CacheStrategy>,
    pub cache_only_statuses: Option<(Vec<u16>, Option<u64>)>,
    pub cache_except_statuses: Option<(Vec<u16>, Option<u64>)>,
}

#[derive(Clone)]
pub enum ExpireMode {
    Datetime,
    Seconds,
    Minutes,
}

#[derive(Clone)]
pub enum CacheStrategy {
    Fixed { ttl_seconds: u64 },
    UsingExpires { field: String, mode: ExpireMode, fallback_ttl: Option<u64> },
    Conditional { calls: u32, window_seconds: u64, ttl_seconds: u64 },
}

#[derive(Clone)]
pub struct AsyncHttpService {
    pub pool: Arc<DatabasePool>,
    pub client: Client,
    pub cache: Option<Arc<dyn Cache>>,
    pub config: ServiceConfig,
}

impl AsyncHttpService {
    pub async fn new(database_url: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let pool = init_pool(database_url).await?;
        Ok(Self {
            pool: Arc::new(pool),
            client: Client::builder().build()?,
            cache: Some(Arc::new(crate::cache::MemoryCache::new())),
            config: ServiceConfig {
                logging_enabled: true,
                rate_limit_enabled: true,
                timeout: None,
                cache: None,
                cache_only_statuses: None,
                cache_except_statuses: None,
            },
        })
    }

    pub fn with_cache(mut self, cache: Option<Arc<dyn Cache>>) -> Self {
        self.cache = cache;
        self
    }

    // Chainable config methods
    pub fn without_logging(mut self) -> Self {
        self.config.logging_enabled = false;
        self
    }

    pub fn with_logging(mut self) -> Self {
        self.config.logging_enabled = true;
        self
    }

    pub fn without_rate_limit(mut self) -> Self {
        self.config.rate_limit_enabled = false;
        self
    }

    pub fn timeout(mut self, seconds: u64) -> Self {
        self.config.timeout = Some(Duration::from_secs(seconds));
        self
    }

    pub fn without_cache(mut self) -> Self {
        self.config.cache = None;
        self
    }

    pub fn with_cache_fixed(mut self, ttl_seconds: u64) -> Self {
        self.config.cache = Some(CacheStrategy::Fixed { ttl_seconds });
        self
    }

    pub fn cache_using_expires(mut self, field: &str, fallback_ttl: Option<u64>) -> Self {
        self.config.cache = Some(CacheStrategy::UsingExpires { field: field.to_string(), mode: ExpireMode::Datetime, fallback_ttl });
        self
    }

    pub fn expires_as_seconds(mut self) -> Self {
        if let Some(CacheStrategy::UsingExpires { field, mode: _, fallback_ttl }) = &self.config.cache {
            self.config.cache = Some(CacheStrategy::UsingExpires { field: field.clone(), mode: ExpireMode::Seconds, fallback_ttl: *fallback_ttl });
        }
        self
    }

    pub fn expires_as_minutes(mut self) -> Self {
        if let Some(CacheStrategy::UsingExpires { field, mode: _, fallback_ttl }) = &self.config.cache {
            self.config.cache = Some(CacheStrategy::UsingExpires { field: field.clone(), mode: ExpireMode::Minutes, fallback_ttl: *fallback_ttl });
        }
        self
    }

    pub fn expires_as_datetime(mut self) -> Self {
        if let Some(CacheStrategy::UsingExpires { field, mode: _, fallback_ttl }) = &self.config.cache {
            self.config.cache = Some(CacheStrategy::UsingExpires { field: field.clone(), mode: ExpireMode::Datetime, fallback_ttl: *fallback_ttl });
        }
        self
    }

    pub fn cache_when(mut self, calls: u32, window_seconds: u64, ttl_seconds: u64) -> Self {
        self.config.cache = Some(CacheStrategy::Conditional { calls, window_seconds, ttl_seconds });
        self
    }

    pub fn cache_only(mut self, statuses: Vec<u16>, ttl: Option<u64>) -> Self {
        self.config.cache_only_statuses = Some((statuses, ttl));
        self.config.cache_except_statuses = None;
        self
    }

    pub fn cache_except(mut self, statuses: Vec<u16>, ttl: Option<u64>) -> Self {
        self.config.cache_except_statuses = Some((statuses, ttl));
        self.config.cache_only_statuses = None;
        self
    }

    pub async fn get(&self, url: &str) -> Result<HttpResponse, Box<dyn std::error::Error + Send + Sync>> {
        self.request_with_method("GET", url, None).await
    }

    pub async fn post(&self, url: &str, body: Option<Value>) -> Result<HttpResponse, Box<dyn std::error::Error + Send + Sync>> {
        self.request_with_method("POST", url, body).await
    }

    /// Generic public request wrapper accepting JSON `Value` body.
    pub async fn request(&self, method: &str, url: &str, body: Option<Value>) -> Result<HttpResponse, Box<dyn std::error::Error + Send + Sync>> {
        self.request_with_method(method, url, body).await
    }

    async fn request_with_method(&self, method: &str, url: &str, body: Option<Value>) -> Result<HttpResponse, Box<dyn std::error::Error + Send + Sync>> {
        let parsed = Url::parse(url)?;
        let domain = parsed.host_str().unwrap_or_default();
        if self.config.rate_limit_enabled && is_blocked(&*self.pool, domain).await? {
            return Err(format!("Domain {} is rate-blocked", domain).into());
        }

        // build cache key
        let key = if let Some(bv) = &body {
            let b = serde_json::to_string(bv).unwrap_or_default();
            format!("{}:{}:{}", method, url, b)
        } else {
            format!("{}:{}", method, url)
        };

        // check cache pre-request
        if let Some(cache_strategy) = &self.config.cache {
            if let Some(cache) = &self.cache {
                match cache_strategy {
                    CacheStrategy::Fixed { ttl_seconds: _ } | CacheStrategy::UsingExpires { .. } => {
                        if let Some(v) = cache.get(&key).await {
                            if let Some(body_s) = v.as_str() {
                                let json = serde_json::from_str::<Value>(body_s).ok();
                                return Ok(HttpResponse { status: 200, body: body_s.to_string(), json });
                            }
                        }
                    }
                    CacheStrategy::Conditional { calls, window_seconds, ttl_seconds: _ } => {
                        // count
                        let counter_key = format!("counter:{}", key);
                        let mut cnt = cache.get(&counter_key).await.and_then(|v| v.as_u64()).unwrap_or(0);
                        cnt += 1;
                        cache.set(&counter_key, json!(cnt), Some(*window_seconds)).await;
                        if cnt >= (*calls as u64) {
                            if let Some(v) = cache.get(&key).await {
                                if let Some(body_s) = v.as_str() {
                                    let json = serde_json::from_str::<Value>(body_s).ok();
                                    return Ok(HttpResponse { status: 200, body: body_s.to_string(), json });
                                }
                            }
                        }
                    }
                }
            }
        }

        let start = Instant::now();
        let req = match method {
            "GET" => self.client.get(url),
            "POST" => self.client.post(url),
            _ => self.client.request(method.parse::<reqwest::Method>()?, url),
        };

        let req = if let Some(b) = &body { req.json(b) } else { req };

        // apply timeout if set
        let req = if let Some(timeout) = self.config.timeout { req.timeout(timeout) } else { req };

        let resp = req.send().await?;
        let elapsed = start.elapsed().as_secs_f64();
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        let json = serde_json::from_str::<Value>(&text).ok();

        // log
        if self.config.logging_enabled {
            let mut newlog = NewHttpRequestLog::new(url.to_string(), method.to_string());
            newlog.status_code = Some(status as i32);
            newlog.response_time = Some(elapsed);
            newlog.response = json.clone().map(|j| j.to_string());
            newlog.payload = body.clone().map(|b| b.to_string());
            let _ = insert_http_log(&*self.pool, &newlog).await;
        }

        // handle 429
        if status == 429 {
            let wait = 15;
            let _ = block_domain(&*self.pool, domain, wait).await;
            return Err(format!("Rate limited: {}", domain).into());
        }

        // evaluate cache storing
        if let Some(cache_strategy) = &self.config.cache {
            if let Some(cache) = &self.cache {
                // status filters
                let mut should_store = true;
                if let Some((only, _)) = &self.config.cache_only_statuses {
                    should_store = only.contains(&(status as u16));
                }
                if let Some((except, _)) = &self.config.cache_except_statuses {
                    if except.contains(&(status as u16)) { should_store = false; }
                }

                if should_store {
                    // possible override TTL from status filters
                    let override_ttl = if let Some((_, ttl)) = &self.config.cache_only_statuses {
                        *ttl
                    } else if let Some((_, ttl)) = &self.config.cache_except_statuses {
                        *ttl
                    } else { None };

                    match cache_strategy {
                        CacheStrategy::Fixed { ttl_seconds } => {
                            let t = override_ttl.unwrap_or(*ttl_seconds);
                            cache.set(&key, json!(text.clone()), Some(t)).await;
                        }
                        CacheStrategy::Conditional { calls: _, window_seconds: _, ttl_seconds } => {
                            let t = override_ttl.unwrap_or(*ttl_seconds);
                            cache.set(&key, json!(text.clone()), Some(t)).await;
                        }
                        CacheStrategy::UsingExpires { field, mode, fallback_ttl } => {
                            if let Some(j) = &json {
                                if let Some(ttl) = extract_ttl_from_json(j, field, mode, *fallback_ttl) {
                                    let t = override_ttl.unwrap_or(ttl);
                                    cache.set(&key, json!(text.clone()), Some(t)).await;
                                } else if let Some(f) = fallback_ttl { let t = override_ttl.unwrap_or(*f); cache.set(&key, json!(text.clone()), Some(t)).await; }
                            }
                        }
                    }
                }
            }
        }

// Helper to extract TTL from response JSON using dot notation
fn extract_ttl_from_json(j: &Value, field: &str, mode: &ExpireMode, fallback: Option<u64>) -> Option<u64> {
    let parts: Vec<&str> = field.split('.').collect();
    let mut cur = j;
    for p in parts {
        if let Some(next) = cur.get(p) {
            cur = next;
        } else {
            return None;
        }
    }

    match mode {
        ExpireMode::Datetime => {
            if let Some(s) = cur.as_str() {
                // try parse RFC3339 or common formats
                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
                    let now = chrono::Utc::now();
                    let then = dt.with_timezone(&chrono::Utc);
                    if then > now {
                        return Some((then - now).num_seconds() as u64);
                    }
                } else if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
                    let then = chrono::Utc.from_utc_datetime(&dt);
                    let now = chrono::Utc::now();
                    if then > now {
                        return Some((then - now).num_seconds() as u64);
                    }
                }
            }
            None
        }
        ExpireMode::Seconds => cur.as_u64().or(fallback),
        ExpireMode::Minutes => cur.as_u64().map(|v| v * 60).or(fallback.map(|v| v * 60)),
    }
}

        Ok(HttpResponse { status, body: text, json })
    }
}
