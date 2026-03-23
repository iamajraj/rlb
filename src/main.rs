mod backend;
mod balancer;
mod cli;
mod config;
mod health;
mod proxy;
mod server;

use std::sync::Arc;

use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use backend::BackendPool;
use config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let args = cli::parse_args();

    // Use CLI backends if provided, otherwise try config file
    let config = if !args.backends.is_empty() {
        Config::from_args(&args)
    } else {
        Config::from_file(&args.config).unwrap_or_else(|_| Config::from_args(&args))
    };

    tracing::info!("Starting rlb on {}", config.bind);

    let pool = Arc::new(BackendPool::new(config.backends.clone()));

    let health_checker = health::HealthChecker::new(
        pool.clone(),
        config.health_check_interval_secs,
        config.health_check_timeout_secs,
    );

    tokio::spawn(async move {
        health_checker.run().await;
    });

    server::run(config, pool).await?;

    Ok(())
}