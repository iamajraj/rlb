use clap::Parser;

#[derive(Parser)]
#[command(name = "rlb")]
#[command(about = "High-performance load balancer")]
pub struct Args {
    #[arg(short, long, default_value = "0.0.0.0:8080")]
    pub bind: String,

    #[arg(short, long, default_value = "round-robin")]
    pub algorithm: String,

    #[arg(long, value_delimiter = ',')]
    pub backends: Vec<String>,

    #[arg(long, default_value = "rlb.toml")]
    pub config: String,

    #[arg(long, default_value = "5")]
    pub health_check_interval_secs: u64,

    #[arg(long, default_value = "3")]
    pub health_check_timeout_secs: u64,

    #[arg(long, default_value = "30")]
    pub connect_timeout_secs: u64,
}

pub fn parse_args() -> Args {
    Args::parse()
}
