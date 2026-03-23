use serde::Deserialize;

use crate::cli::Args;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub bind: String,
    pub algorithm: Algorithm,
    pub backends: Vec<BackendConfig>,
    #[serde(default = "default_health_interval")]
    pub health_check_interval_secs: u64,
    #[serde(default = "default_health_timeout")]
    pub health_check_timeout_secs: u64,
    #[serde(default = "default_connect_timeout")]
    #[allow(dead_code)]
    pub connect_timeout_secs: u64,
}

fn default_health_interval() -> u64 {
    5
}
fn default_health_timeout() -> u64 {
    3
}
fn default_connect_timeout() -> u64 {
    30
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Algorithm {
    #[default]
    RoundRobin,
    LeastConnections,
    WeightedRoundRobin,
    Random,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BackendConfig {
    pub address: String,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default = "default_max_connections")]
    pub max_connections: usize,
}

fn default_weight() -> u32 {
    1
}
fn default_max_connections() -> usize {
    1000
}

impl Config {
    pub fn from_file(path: &str) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn from_args(args: &Args) -> Self {
        let algorithm = match args.algorithm.as_str() {
            "round-robin" => Algorithm::RoundRobin,
            "least-connections" => Algorithm::LeastConnections,
            "weighted-round-robin" => Algorithm::WeightedRoundRobin,
            "random" => Algorithm::Random,
            _ => Algorithm::RoundRobin,
        };

        let backends = args
            .backends
            .iter()
            .map(|addr| BackendConfig {
                address: addr.clone(),
                weight: 1,
                max_connections: 1000,
            })
            .collect();

        Self {
            bind: args.bind.clone(),
            algorithm,
            backends,
            health_check_interval_secs: args.health_check_interval_secs,
            health_check_timeout_secs: args.health_check_timeout_secs,
            connect_timeout_secs: args.connect_timeout_secs,
        }
    }
}
