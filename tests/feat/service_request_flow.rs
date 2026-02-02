use http_service::services::http::AsyncHttpService;
use http_service::db::DatabasePool;
use sqlx::Executor;
use std::net::TcpListener;
use std::io::{Read, Write};

// A tiny synchronous TCP server that returns a basic HTTP response for one request.
fn spawn_simple_server() -> (std::thread::JoinHandle<()>, String) {
    // bind to port 0 to get an available port
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().unwrap();
    let url = format!("http://127.0.0.1:{}", addr.port());

    let handle = std::thread::spawn(move || {
        // accept a single connection and respond
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 1024];
            // read request but ignore content
            let _ = stream.read(&mut buf);
            let response = "HTTP/1.1 200 OK\r\nContent-Length: 13\r\n\r\nHello, world!";
            let _ = stream.write_all(response.as_bytes());
        }
    });

    (handle, url)
}

#[tokio::test]
async fn service_performs_request_and_logs() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (server_thread, url) = spawn_simple_server();

    // create service with sqlite memory DB
    let svc = AsyncHttpService::new("sqlite::memory:").await?;

    // ensure tables exist for the demo (create via inner pool)
    if let DatabasePool::Sqlite(p) = &*svc.pool {
        p.execute(
            r#"CREATE TABLE IF NOT EXISTS http_request_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL,
                method TEXT NOT NULL,
                payload TEXT,
                headers TEXT,
                response TEXT,
                status_code INTEGER,
                response_time REAL,
                error_message TEXT,
                created_at TEXT DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT DEFAULT CURRENT_TIMESTAMP
            );"#,
        )
        .await?;
        p.execute(
            r#"CREATE TABLE IF NOT EXISTS rate_limit_controls (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                domain TEXT NOT NULL UNIQUE,
                blocked_at TEXT NOT NULL,
                wait_time_minutes INTEGER DEFAULT 15,
                unblock_at TEXT NOT NULL,
                created_at TEXT DEFAULT CURRENT_TIMESTAMP,
                updated_at TEXT DEFAULT CURRENT_TIMESTAMP
            );"#,
        )
        .await?;
    }

    // perform a GET via the service to our simple server
    let resp = svc.get(&format!("{}/", url)).await?;
    assert_eq!(resp.status, 200);

    // check DB for a log
    if let DatabasePool::Sqlite(p) = &*svc.pool {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(1) FROM http_request_logs")
            .fetch_one(p)
            .await?;
        assert!(count >= 1);
    }

    // join server thread
    let _ = server_thread.join();

    Ok(())
}
