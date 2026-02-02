use crate::services::http::{AsyncHttpService, HttpResponse};
use serde_json::Value;
use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::{Semaphore, Mutex};
use tokio::time::{sleep, Duration};
use url::Url;
use rand::Rng;

#[derive(Clone)]
pub struct BatchRequest {
    pub method: String,
    pub url: String,
    pub body: Option<Value>,
}

pub struct BatchResult {
    pub responses: Vec<Result<HttpResponse, String>>,
}

#[derive(Clone, Debug)]
pub struct BatchOptions {
    pub retries: u32,
    pub concurrency: usize,
    pub per_domain_concurrency: usize,
    pub backoff_base_ms: u64,
    pub backoff_max_ms: u64,
}

impl Default for BatchOptions {
    fn default() -> Self {
        Self {
            retries: 2,
            concurrency: 10,
            per_domain_concurrency: 2,
            backoff_base_ms: 200,
            backoff_max_ms: 10_000,
        }
    }
}

impl AsyncHttpService {
    /// Execute multiple requests in parallel with options including retries, per-domain grouping and backoff.
    pub async fn batch_with_options(&self, requests: Vec<BatchRequest>, options: BatchOptions) -> BatchResult {
        let svc = Arc::new(self.clone());
        let global_sem = Arc::new(Semaphore::new(options.concurrency));
        let domain_map: Arc<Mutex<HashMap<String, Arc<Semaphore>>>> = Arc::new(Mutex::new(HashMap::new()));

        let mut futures = Vec::with_capacity(requests.len());

        for req in requests.into_iter() {
            let svc = svc.clone();
            let gsem = global_sem.clone();
            let dmap = domain_map.clone();
            let opts = options.clone();
            futures.push(tokio::spawn(async move {
                // Acquire global permit
                let _g = gsem.acquire().await.expect("semaphore closed");

                // determine domain
                let domain = Url::parse(&req.url).ok().and_then(|u| u.host_str().map(|s| s.to_string())).unwrap_or_default();

                // get or create domain semaphore
                let domain_sem = {
                    let mut map = dmap.lock().await;
                    map.entry(domain.clone())
                        .or_insert_with(|| Arc::new(Semaphore::new(opts.per_domain_concurrency)))
                        .clone()
                };

                let _d = domain_sem.acquire().await.expect("domain semaphore closed");

                // attempt with retries and backoff
                let mut attempt = 0u32;
                loop {
                    let res = svc.request(&req.method, &req.url, req.body.clone()).await;
                    match res {
                        Ok(r) => return Ok(r),
                        Err(e) => {
                            if attempt >= opts.retries {
                                return Err(e.to_string());
                            }
                            // compute exponential backoff with jitter
                            let base = opts.backoff_base_ms as f64 * (2f64.powi(attempt as i32));
                            let mut delay = base.min(opts.backoff_max_ms as f64) as u64;
                            // jitter 0.5..1.5
                            let jitter_factor: f64 = rand::thread_rng().gen_range(0.5..1.5);
                            delay = ((delay as f64) * jitter_factor) as u64;
                            sleep(Duration::from_millis(delay)).await;
                            attempt += 1;
                            continue;
                        }
                    }
                }
            }));
        }

        let mut responses = Vec::with_capacity(futures.len());
        for f in futures {
            match f.await {
                Ok(Ok(r)) => responses.push(Ok(r)),
                Ok(Err(e)) => responses.push(Err(e)),
                Err(join_err) => responses.push(Err(format!("task join error: {}", join_err))),
            }
        }

        BatchResult { responses }
    }
}
