use clap::{Parser, Subcommand};
use http_service::AsyncHttpService;

#[derive(Parser)]
#[command(author, version, about = "HTTP Service CLI", long_about = None)]
struct Cli {
    /// Database URL (sqlite file path or sqlx-compatible URL)
    #[arg(short, long, default_value = "sqlite://./http_service.db")]
    db: String,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// List active blocked domains
    ListBlocks,
    /// Unblock a domain
    Unblock {
        domain: String,
    },
    /// Clean expired blocks
    CleanBlocks,
    /// Clean old logs (provide days)
    CleanLogs {
        #[arg(short, long)]
        days: Option<i64>,
    },
    /// Clear in-memory cache
    ClearCache,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let svc = match AsyncHttpService::new(&cli.db).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to init service: {}", e);
            std::process::exit(1);
        }
    };

    match &cli.command {
        Some(Commands::ListBlocks) => {
            match http_service::db::list_active_blocks(&svc.pool).await {
                Ok(rows) => {
                    for r in rows {
                        println!(
                            "{} -> unblock at {} (wait {}m)",
                            r.domain,
                            (&r.unblock_at).as_deref().unwrap_or("unknown"),
                            r.wait_time_minutes
                        );
                    }
                }
                Err(e) => eprintln!("Error: {}", e),
            }
        }
        Some(Commands::Unblock { domain }) => {
            match http_service::db::unblock_domain(&svc.pool, domain).await {
                Ok(true) => println!("Unblocked {}", domain),
                Ok(false) => println!("No block found for {}", domain),
                Err(e) => eprintln!("Error: {}", e),
            }
        }
        Some(Commands::CleanBlocks) => {
            match http_service::db::clean_expired_blocks(&svc.pool).await {
                Ok(n) => println!("Deleted {} expired blocks", n),
                Err(e) => eprintln!("Error: {}", e),
            }
        }
        Some(Commands::CleanLogs { days }) => {
            match http_service::db::clean_old_logs(&svc.pool, *days).await {
                Ok(n) => println!("Deleted {} old logs", n),
                Err(e) => eprintln!("Error: {}", e),
            }
        }
        Some(Commands::ClearCache) => {
            if let Some(cache) = &svc.cache {
                cache.clear().await;
                println!("Cache cleared");
            } else {
                println!("No cache configured");
            }
        }
        None => {
            println!("Service initialized (DB: {})", cli.db);
        }
    }
}
