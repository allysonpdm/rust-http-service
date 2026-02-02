use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct NewHttpRequestLog {
    pub url: String,
    pub method: String,
    pub payload: Option<String>,
    pub headers: Option<String>,
    pub response: Option<String>,
    pub status_code: Option<i32>,
    pub response_time: Option<f64>,
    pub error_message: Option<String>,
}

impl NewHttpRequestLog {
    pub fn new(url: impl Into<String>, method: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            method: method.into(),
            payload: None,
            headers: None,
            response: None,
            status_code: None,
            response_time: None,
            error_message: None,
        }
    }
}
