use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;

use crate::config::BackendConfig;

#[derive(Debug)]
pub struct Backend {
    pub address: String,
    pub weight: u32,
    #[allow(dead_code)]
    pub max_connections: usize,
    pub connections: AtomicU64,
    pub healthy: RwLock<bool>,
    pub total_requests: AtomicU64,
    pub failed_requests: AtomicU64,
}

impl Backend {
    pub fn new(config: &BackendConfig) -> Self {
        Self {
            address: config.address.clone(),
            weight: config.weight,
            max_connections: config.max_connections,
            connections: AtomicU64::new(0),
            healthy: RwLock::new(true),
            total_requests: AtomicU64::new(0),
            failed_requests: AtomicU64::new(0),
        }
    }

    pub fn is_healthy(&self) -> bool {
        *self.healthy.read()
    }

    pub fn set_healthy(&self, healthy: bool) {
        *self.healthy.write() = healthy;
    }

    pub fn connections(&self) -> u64 {
        self.connections.load(Ordering::Relaxed)
    }

    pub fn inc_connections(&self) {
        self.connections.fetch_add(1, Ordering::Relaxed);
        self.total_requests.fetch_add(1, Ordering::Relaxed);
    }

    pub fn dec_connections(&self) {
        self.connections.fetch_sub(1, Ordering::Relaxed);
    }

    pub fn record_failure(&self) {
        self.failed_requests.fetch_add(1, Ordering::Relaxed);
    }

    pub fn stats(&self) -> BackendStats {
        BackendStats {
            address: self.address.clone(),
            healthy: *self.healthy.read(),
            connections: self.connections.load(Ordering::Relaxed),
            total_requests: self.total_requests.load(Ordering::Relaxed),
            failed_requests: self.failed_requests.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BackendStats {
    pub address: String,
    pub healthy: bool,
    pub connections: u64,
    pub total_requests: u64,
    pub failed_requests: u64,
}

#[derive(Debug)]
pub struct BackendPool {
    backends: Arc<RwLock<Vec<Arc<Backend>>>>,
    current: AtomicU32,
}

impl Clone for BackendPool {
    fn clone(&self) -> Self {
        Self {
            backends: self.backends.clone(),
            current: AtomicU32::new(self.current.load(Ordering::Relaxed)),
        }
    }
}

impl BackendPool {
    pub fn new(configs: Vec<BackendConfig>) -> Self {
        let backends: Vec<Arc<Backend>> =
            configs.iter().map(|c| Arc::new(Backend::new(c))).collect();

        Self {
            backends: Arc::new(RwLock::new(backends)),
            current: AtomicU32::new(0),
        }
    }

    pub fn backends(&self) -> Vec<Arc<Backend>> {
        self.backends.read().clone()
    }

    pub fn healthy_backends(&self) -> Vec<Arc<Backend>> {
        self.backends
            .read()
            .iter()
            .filter(|b| b.is_healthy())
            .cloned()
            .collect()
    }

    pub fn stats(&self) -> Vec<BackendStats> {
        self.backends.read().iter().map(|b| b.stats()).collect()
    }

    pub fn next_index(&self) -> u32 {
        self.current.fetch_add(1, Ordering::Relaxed)
    }
}
