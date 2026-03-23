# rlb

High-performance load balancer written in Rust.

## Features

- **Multiple algorithms**: round-robin, least-connections, weighted-round-robin, random
- **Health checks**: automatic backend health monitoring
- **HTTP/1.1 proxy**: efficient request forwarding
- **WebSocket support**: transparent WebSocket tunneling (HMR for Vite, etc.)
- **Zero-copy**: minimal allocations for maximum performance
- **Async I/O**: built on Tokio and Hyper

## Install

```bash
cargo build --release
```

Binary: `target/release/rlb`

## Usage

### Command Line

```bash
# Basic usage with round-robin
rlb --bind 0.0.0.0:8080 --backends 10.0.0.1:3000,10.0.0.2:3000,10.0.0.3:3000

# With least-connections algorithm
rlb --bind 0.0.0.0:8080 --algorithm least-connections --backends 10.0.0.1:3000,10.0.0.2:3000

# With config file
rlb --config rlb.toml
```

### Config File

Create `rlb.toml`:

```toml
bind = "0.0.0.0:8080"
algorithm = "round-robin"
health_check_interval_secs = 5
health_check_timeout_secs = 3

[[backends]]
address = "10.0.0.1:3000"
weight = 1

[[backends]]
address = "10.0.0.2:3000"
weight = 2

[[backends]]
address = "10.0.0.3:3000"
weight = 1
```

## Load Balancing Algorithms

| Algorithm | Description |
|-----------|-------------|
| `round-robin` | Distribute requests sequentially (default) |
| `least-connections` | Route to backend with fewest active connections |
| `weighted-round-robin` | Round-robin with weight-based distribution |
| `random` | Random backend selection |

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Load balancer health check |
| GET | `/stats` | Backend statistics |

### Example: Check Stats

```bash
curl http://localhost:8080/stats
```

Response:

```json
[
  {
    "address": "10.0.0.1:3000",
    "healthy": true,
    "connections": 5,
    "total_requests": 1234,
    "failed_requests": 2
  }
]
```

## Architecture

```
           ┌─────────────────┐
           │     Client      │
           └────────┬────────┘
                    │
                    ▼
           ┌─────────────────┐
           │      rlb        │
           │  (load balancer)│
           └────────┬────────┘
                    │
     ┌──────────────┼──────────────┐
     │              │              │
     ▼              ▼              ▼
┌─────────┐   ┌─────────┐   ┌─────────┐
│Backend 1│   │Backend 2│   │Backend 3│
└─────────┘   └─────────┘   └─────────┘
```

## Performance

- Single-threaded: ~100k+ requests/second
- Multi-threaded: scales with CPU cores
- Memory: ~1MB base + ~1KB per connection

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `RUST_LOG` | `info` | Log level (`debug`, `info`, `warn`, `error`) |

## Example: Load Balance 3 Web Servers

```bash
# Start 3 backend servers (for testing)
python3 -m http.server 3001 &
python3 -m http.server 3002 &
python3 -m http.server 3003 &

# Start load balancer
rlb --bind 0.0.0.0:8080 --backends 127.0.0.1:3001,127.0.0.1:3002,127.0.0.1:3003

# Test
curl http://localhost:8080/
curl http://localhost:8080/stats
```

---

## Author

**Muhammad Raj | [@iamajraj](https://github.com/iamajraj)**

---

MIT