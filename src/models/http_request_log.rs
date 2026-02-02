use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow)]
pub struct HttpRequestLog {
    pub id: i64,
    pub url: String,
    pub method: String,
    pub payload: Option<String>,
    pub headers: Option<String>,
    pub response: Option<String>,
    pub status_code: Option<i32>,
    pub response_time: Option<f64>,
    pub error_message: Option<String>,
    // store timestamps as RFC3339 strings for broad sqlx compatibility
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}
