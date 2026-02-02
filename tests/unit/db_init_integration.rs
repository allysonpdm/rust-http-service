use http_service::db::{init_pool, insert_http_log, NewHttpRequestLog, DatabasePool};

#[tokio::test]
async fn init_pool_and_insert_via_init() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // init via public API
    let pool = init_pool("sqlite::memory:").await?;

    // create tables on inner sqlite pool when applicable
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

    let new = NewHttpRequestLog::new("http://example.test", "GET");
    insert_http_log(&pool, &new).await?;

    if let DatabasePool::Sqlite(p) = &pool {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(1) FROM http_request_logs")
            .fetch_one(p)
            .await?;
        assert!(count >= 1);
    }

    Ok(())
}