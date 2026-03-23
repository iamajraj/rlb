use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpStream;

use crate::backend::BackendPool;

pub struct HealthChecker {
    pool: Arc<BackendPool>,
    interval_secs: u64,
    timeout_secs: u64,
}

impl HealthChecker {
    pub fn new(pool: Arc<BackendPool>, interval_secs: u64, timeout_secs: u64) -> Self {
        Self { pool, interval_secs, timeout_secs }
    }

    pub async fn run(&self) {
        let mut interval = tokio::time::interval(Duration::from_secs(self.interval_secs));

        loop {
            interval.tick().await;
            self.check_all().await;
        }
    }

    async fn check_all(&self) {
        let backends = self.pool.backends();

        for backend in backends {
            let healthy = self.check_backend(&backend.address).await;
            
            let was_healthy = backend.is_healthy();
            backend.set_healthy(healthy);

            if was_healthy != healthy {
                tracing::info!(
                    "Backend {} is now {}",
                    backend.address,
                    if healthy { "healthy" } else { "unhealthy" }
                );
            }
        }
    }

    async fn check_backend(&self, address: &str) -> bool {
        let addr = address.replace("http://", "").replace("https://", "");
        
        match tokio::time::timeout(
            Duration::from_secs(self.timeout_secs),
            TcpStream::connect(&addr)
        ).await {
            Ok(Ok(_)) => true,
            Ok(Err(e)) => {
                tracing::debug!("Health check failed for {}: {}", address, e);
                false
            }
            Err(_) => {
                tracing::debug!("Health check timeout for {}", address);
                false
            }
        }
    }
}