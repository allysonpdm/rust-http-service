use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Serialize, Deserialize, FromRow)]
pub struct RateLimitControl {
    pub id: i64,
    pub domain: String,
    pub blocked_at: Option<String>,
    pub wait_time_minutes: i32,
    pub unblock_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}
