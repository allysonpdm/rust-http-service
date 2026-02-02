// Minimal, single-file clean implementation for `src/db/mod.rs`.
// Keeps multi-DB support shape but implements only the connect/init stubs
// to restore compileability. We'll expand with helpers later.

use sqlx::{AnyPool, sqlite::SqlitePool};
use std::error::Error;

use crate::models::rate_limit_control::RateLimitControl;
pub use crate::models::NewHttpRequestLog;

#[derive(Debug, Clone)]
pub enum DatabasePool {
    Sqlite(SqlitePool),
    Any(AnyPool),
}

#[derive(Debug)]
struct DbConnectError(String);
impl std::fmt::Display for DbConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl Error for DbConnectError {}

impl DatabasePool {
    /// Connect to the provided database URL.
    ///
    /// - If the URL looks like sqlite, use `SqlitePool`.
    /// - Otherwise attempt `AnyPool::connect`, spawning the connect call so
    ///   we can detect a panic (which sqlx emits when no drivers are compiled in)
    ///   and return a friendly error instead of letting the process panic.
    pub async fn connect(database_url: &str) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let url = database_url.to_lowercase();
        let is_sqlite = url.starts_with("sqlite") || url.contains(".db") || url.contains("memory") && url.contains("sqlite");

        if is_sqlite {
            let pool = SqlitePool::connect(database_url).await.map_err(|e| Box::new(e) as Box<dyn Error + Send + Sync>)?;
            return Ok(DatabasePool::Sqlite(pool));
        }

        // For AnyPool, run the connect inside a spawned task so we can catch panics
        // (sqlx currently panics when no drivers are compiled). If the task panics
        // we map it to a good error message explaining how to fix Cargo.toml.
        let db = database_url.to_string();
        let handle = tokio::spawn(async move { AnyPool::connect(&db).await });

        match handle.await {
            Ok(Ok(pool)) => Ok(DatabasePool::Any(pool)),
            Ok(Err(e)) => Err(Box::new(e) as Box<dyn Error + Send + Sync>),
            Err(join_err) => {
                if join_err.is_panic() {
                    let msg = "sqlx::AnyPool connection panicked — likely no SQL drivers were compiled into this binary.\n\
                               Enable the appropriate sqlx feature(s) in Cargo.toml (e.g. \"sqlx/sqlite\", \"sqlx/postgres\" or \"sqlx/mysql\") or avoid using AnyPool.";
                    return Err(Box::new(DbConnectError(msg.to_string())));
                }
                let msg = format!("failed to join AnyPool connect task: {}", join_err);
                Err(Box::new(DbConnectError(msg)))
            }
        }
    }
}

pub async fn init_pool(database_url: &str) -> Result<DatabasePool, Box<dyn Error + Send + Sync>> {
    DatabasePool::connect(database_url).await
}

// Helper stubs: keep as stubs for now so call sites compile. We'll iterate
// on implementing real queries next. They intentionally accept &DatabasePool
// so we can later match and run SQL against the correct pool type.
pub async fn insert_http_log(pool: &DatabasePool, log: &NewHttpRequestLog) -> Result<(), sqlx::Error> {
    match pool {
        DatabasePool::Sqlite(p) => {
            sqlx::query(
                "INSERT INTO http_request_logs (url, method, payload, headers, response, status_code, response_time, error_message, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, datetime('now'), datetime('now'))",
            )
            .bind(&log.url)
            .bind(&log.method)
            .bind(&log.payload)
            .bind(&log.headers)
            .bind(&log.response)
            .bind(&log.status_code)
            .bind(&log.response_time)
            .bind(&log.error_message)
            .execute(p)
            .await
            .map(|_| ())
        }
        DatabasePool::Any(p) => {
            sqlx::query(
                "INSERT INTO http_request_logs (url, method, payload, headers, response, status_code, response_time, error_message, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now(), now())",
            )
            .bind(&log.url)
            .bind(&log.method)
            .bind(&log.payload)
            .bind(&log.headers)
            .bind(&log.response)
            .bind(&log.status_code)
            .bind(&log.response_time)
            .bind(&log.error_message)
            .execute(p)
            .await
            .map(|_| ())
        }
    }
}

pub async fn is_blocked(pool: &DatabasePool, domain: &str) -> Result<bool, sqlx::Error> {
    match pool {
        DatabasePool::Sqlite(p) => {
            let row = sqlx::query("SELECT 1 FROM rate_limit_controls WHERE domain = ? AND unblock_at > datetime('now') LIMIT 1")
                .bind(domain)
                .fetch_optional(p)
                .await?;
            Ok(row.is_some())
        }
        DatabasePool::Any(p) => {
            let row = sqlx::query("SELECT 1 FROM rate_limit_controls WHERE domain = $1 AND unblock_at > now() LIMIT 1")
                .bind(domain)
                .fetch_optional(p)
                .await?;
            Ok(row.is_some())
        }
    }
}

pub async fn block_domain(pool: &DatabasePool, domain: &str, wait_minutes: i32) -> Result<(), sqlx::Error> {
    match pool {
        DatabasePool::Sqlite(p) => {
            sqlx::query(
                "INSERT INTO rate_limit_controls (domain, blocked_at, wait_time_minutes, unblock_at, created_at, updated_at) VALUES (?, datetime('now'), ?, datetime('now', '+' || ? || ' minutes'), datetime('now'), datetime('now')) ON CONFLICT(domain) DO UPDATE SET blocked_at = datetime('now'), wait_time_minutes = excluded.wait_time_minutes, unblock_at = excluded.unblock_at, updated_at = datetime('now')",
            )
            .bind(domain)
            .bind(wait_minutes)
            .bind(wait_minutes)
            .execute(p)
            .await
            .map(|_| ())
        }
        DatabasePool::Any(p) => {
            sqlx::query(
                "INSERT INTO rate_limit_controls (domain, blocked_at, wait_time_minutes, unblock_at, created_at, updated_at) VALUES ($1, now(), $2, now() + ($3 || ' minutes')::interval, now(), now()) ON CONFLICT (domain) DO UPDATE SET blocked_at = now(), wait_time_minutes = EXCLUDED.wait_time_minutes, unblock_at = EXCLUDED.unblock_at, updated_at = now()",
            )
            .bind(domain)
            .bind(wait_minutes)
            .bind(wait_minutes)
            .execute(p)
            .await
            .map(|_| ())
        }
    }
}

pub async fn unblock_domain(pool: &DatabasePool, domain: &str) -> Result<bool, sqlx::Error> {
    match pool {
        DatabasePool::Sqlite(p) => {
            let res = sqlx::query("DELETE FROM rate_limit_controls WHERE domain = ?")
                .bind(domain)
                .execute(p)
                .await?;
            Ok(res.rows_affected() > 0)
        }
        DatabasePool::Any(p) => {
            let res = sqlx::query("DELETE FROM rate_limit_controls WHERE domain = $1")
                .bind(domain)
                .execute(p)
                .await?;
            Ok(res.rows_affected() > 0)
        }
    }
}

pub async fn clean_expired_blocks(pool: &DatabasePool) -> Result<u64, sqlx::Error> {
    match pool {
        DatabasePool::Sqlite(p) => {
            let res = sqlx::query("DELETE FROM rate_limit_controls WHERE unblock_at <= datetime('now')")
                .execute(p)
                .await?;
            Ok(res.rows_affected())
        }
        DatabasePool::Any(p) => {
            let res = sqlx::query("DELETE FROM rate_limit_controls WHERE unblock_at <= now()")
                .execute(p)
                .await?;
            Ok(res.rows_affected())
        }
    }
}

pub async fn clean_old_logs(pool: &DatabasePool, retention_days: Option<i64>) -> Result<u64, sqlx::Error> {
    let days = match retention_days {
        Some(d) => d,
        None => return Ok(0),
    };

    match pool {
        DatabasePool::Sqlite(p) => {
            let res = sqlx::query("DELETE FROM http_request_logs WHERE created_at <= datetime('now', '-' || ? || ' days')")
                .bind(days)
                .execute(p)
                .await?;
            Ok(res.rows_affected())
        }
        DatabasePool::Any(p) => {
            let res = sqlx::query("DELETE FROM http_request_logs WHERE created_at <= now() - ($1 || ' days')::interval")
                .bind(days)
                .execute(p)
                .await?;
            Ok(res.rows_affected())
        }
    }
}

pub async fn list_active_blocks(pool: &DatabasePool) -> Result<Vec<RateLimitControl>, sqlx::Error> {
    match pool {
        DatabasePool::Sqlite(p) => {
            let rows = sqlx::query_as::<_, RateLimitControl>("SELECT id, domain, blocked_at, wait_time_minutes, unblock_at, created_at, updated_at FROM rate_limit_controls WHERE unblock_at > datetime('now')")
                .fetch_all(p)
                .await?;
            Ok(rows)
        }
        DatabasePool::Any(p) => {
            let rows = sqlx::query_as::<_, RateLimitControl>("SELECT id, domain, blocked_at, wait_time_minutes, unblock_at, created_at, updated_at FROM rate_limit_controls WHERE unblock_at > now()")
                .fetch_all(p)
                .await?;
            Ok(rows)
        }
    }
}


// Tests were moved to `src/tests/mod.rs` to centralize test logic.

