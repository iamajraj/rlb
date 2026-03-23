use std::sync::Arc;

use crate::backend::{Backend, BackendPool};
use crate::config::Algorithm;

pub struct LoadBalancer {
    pool: BackendPool,
    algorithm: Algorithm,
}

impl LoadBalancer {
    pub fn new(pool: BackendPool, algorithm: Algorithm) -> Self {
        Self { pool, algorithm }
    }

    pub fn select(&self) -> Option<Arc<Backend>> {
        let backends = self.pool.healthy_backends();
        if backends.is_empty() {
            return None;
        }

        match self.algorithm {
            Algorithm::RoundRobin => self.round_robin(&backends),
            Algorithm::LeastConnections => self.least_connections(&backends),
            Algorithm::WeightedRoundRobin => self.weighted_round_robin(&backends),
            Algorithm::Random => self.random(&backends),
        }
    }

    fn round_robin(&self, backends: &[Arc<Backend>]) -> Option<Arc<Backend>> {
        let len = backends.len();
        let idx = self.pool.next_index() as usize % len;
        backends.get(idx).cloned()
    }

    fn least_connections(&self, backends: &[Arc<Backend>]) -> Option<Arc<Backend>> {
        backends.iter().min_by_key(|b| b.connections()).cloned()
    }

    fn weighted_round_robin(&self, backends: &[Arc<Backend>]) -> Option<Arc<Backend>> {
        let total_weight: u32 = backends.iter().map(|b| b.weight).sum();
        if total_weight == 0 {
            return backends.first().cloned();
        }

        let counter = self.pool.next_index() % total_weight;
        let mut weight_sum = 0u32;

        for backend in backends {
            weight_sum += backend.weight;
            if counter < weight_sum {
                return Some(backend.clone());
            }
        }

        backends.first().cloned()
    }

    fn random(&self, backends: &[Arc<Backend>]) -> Option<Arc<Backend>> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let idx = nanos as usize % backends.len();
        backends.get(idx).cloned()
    }

    pub fn stats(&self) -> Vec<crate::backend::BackendStats> {
        self.pool.stats()
    }
}
