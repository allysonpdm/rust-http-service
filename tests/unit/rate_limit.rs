use http_service::db;
use http_service::models::RateLimitControl;

#[tokio::test]
async fn test_block_and_unblock_domain() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let pool = crate::common::setup_sqlite().await?;
    let dbp = db::DatabasePool::Sqlite(pool.clone());

    let domain = "example.test";

    assert!(!db::is_blocked(&dbp, domain).await?);

    db::block_domain(&dbp, domain, 1).await?;
    assert!(db::is_blocked(&dbp, domain).await?);

    let removed = db::unblock_domain(&dbp, domain).await?;
    assert!(removed);
    assert!(!db::is_blocked(&dbp, domain).await?);

    Ok(())
}

#[tokio::test]
async fn test_clean_expired_blocks_and_list() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let pool = crate::common::setup_sqlite().await?;
    let dbp = db::DatabasePool::Sqlite(pool.clone());

    sqlx::query(r#"INSERT INTO rate_limit_controls (domain, blocked_at, wait_time_minutes, unblock_at, created_at, updated_at) VALUES (?, datetime("now",'-1 day'), 10, datetime("now",'-1 day'), datetime("now"), datetime("now"))"#)
        .bind("old.example")
        .execute(&pool)
        .await?;

    sqlx::query(r#"INSERT INTO rate_limit_controls (domain, blocked_at, wait_time_minutes, unblock_at, created_at, updated_at) VALUES (?, datetime("now"), 10, datetime("now",'+1 day'), datetime("now"), datetime("now"))"#)
        .bind("future.example")
        .execute(&pool)
        .await?;

    let list_before = db::list_active_blocks(&dbp).await?;
    assert!(list_before.iter().any(|r: &RateLimitControl| r.domain == "future.example"));

    let removed = db::clean_expired_blocks(&dbp).await?;
    assert!(removed >= 1);

    let list_after = db::list_active_blocks(&dbp).await?;
    assert!(!list_after.iter().any(|r: &RateLimitControl| r.domain == "old.example"));

    Ok(())
}
