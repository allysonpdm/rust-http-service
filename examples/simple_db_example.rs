use http_service::db::{init_pool, insert_http_log, NewHttpRequestLog, DatabasePool};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Init an in-memory sqlite pool
    let pool = init_pool("sqlite::memory:").await?;

    // If we need to create tables for demo, get inner pool
    if let DatabasePool::Sqlite(p) = &pool {
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS http_request_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                method TEXT NOT NULL,
                payload TEXT,
                headers TEXT,
                response TEXT,
                status_code INTEGER,
                response_time REAL,
                error_message TEXT,
                created_at TEXT DEFAULT (datetime('now')),
                updated_at TEXT DEFAULT (datetime('now'))
            );",
        )
        .execute(p)
        .await?;
    }

    let new = NewHttpRequestLog::new("http://example.com", "GET");
    insert_http_log(&pool, &new).await?;
    println!("Inserted log via example");
    Ok(())
}
