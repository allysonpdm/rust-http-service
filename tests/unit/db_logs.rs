use http_service::db::{self, DatabasePool, NewHttpRequestLog};

#[tokio::test]
async fn test_insert_and_clean_logs() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let pool = crate::common::setup_sqlite().await?;
    let dbp = DatabasePool::Sqlite(pool.clone());

    let new = NewHttpRequestLog::new("http://example.test", "GET");
    db::insert_http_log(&dbp, &new).await?;

    let count: i64 = sqlx::query_scalar("SELECT COUNT(1) FROM http_request_logs")
        .fetch_one(&pool)
        .await?;
    assert!(count >= 1);

    let deleted = db::clean_old_logs(&dbp, Some(0)).await?;
    assert!(deleted >= 1);

    Ok(())
}
