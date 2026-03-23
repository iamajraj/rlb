use std::sync::Arc;

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::header::{CONNECTION, UPGRADE};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::upgrade::Upgraded;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::io::{copy_bidirectional, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::backend::BackendPool;
use crate::balancer::LoadBalancer;
use crate::config::Config;
use crate::proxy::Proxy;

pub async fn run(config: Config, pool: Arc<BackendPool>) -> anyhow::Result<()> {
    let balancer = Arc::new(LoadBalancer::new((*pool).clone(), config.algorithm.clone()));
    let proxy = Arc::new(Proxy::new(balancer.clone()));

    let listener = TcpListener::bind(&config.bind).await?;
    tracing::info!("Listening on {}", config.bind);

    loop {
        let (stream, _remote_addr) = listener.accept().await?;
        let io = TokioIo::new(stream);

        let proxy = proxy.clone();
        let balancer = balancer.clone();

        tokio::spawn(async move {
            let service = service_fn(move |req: Request<Incoming>| {
                let proxy = proxy.clone();
                let balancer = balancer.clone();

                async move {
                    handle_request(req, proxy, balancer).await
                }
            });

            if let Err(e) = http1::Builder::new()
                .serve_connection(io, service)
                .with_upgrades()
                .await
            {
                tracing::debug!("Connection error: {}", e);
            }
        });
    }
}

async fn handle_request(
    req: Request<Incoming>,
    proxy: Arc<Proxy>,
    balancer: Arc<LoadBalancer>,
) -> Result<Response<Full<Bytes>>, hyper::Error> {
    let method = req.method().clone();
    let path = req.uri().path().to_string();

    if method == Method::GET && path == "/health" {
        return Ok(Response::builder()
            .status(200)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(r#"{"status":"healthy"}"#)))
            .unwrap());
    }

    if method == Method::GET && path == "/stats" {
        let stats = balancer.stats();
        let json = serde_json::to_string(&stats).unwrap_or_default();
        return Ok(Response::builder()
            .status(200)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(json)))
            .unwrap());
    }

    // Check for WebSocket upgrade
    if is_websocket_request(&req) {
        tracing::info!("WebSocket upgrade: {}", path);
        return handle_websocket_upgrade(req, balancer).await;
    }

    match proxy.forward(req).await {
        Ok(response) => Ok(response),
        Err(e) => {
            tracing::error!("Proxy error: {}", e);
            Ok(Response::builder()
                .status(502)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(format!(
                    r#"{{"error":"{}"}}"#,
                    e
                ))))
                .unwrap())
        }
    }
}

async fn handle_websocket_upgrade(
    req: Request<Incoming>,
    balancer: Arc<LoadBalancer>,
) -> Result<Response<Full<Bytes>>, hyper::Error> {
    let path = req.uri().path_and_query().map(|pq| pq.as_str()).unwrap_or("/").to_string();
    let headers = req.headers().clone();

    let backend = match balancer.select() {
        Some(b) => b,
        None => {
            return Ok(Response::builder()
                .status(503)
                .body(Full::new(Bytes::from(r#"{"error":"No backend"}"#)))
                .unwrap());
        }
    };

    let backend_addr = backend.address.clone();

    // Get the upgrade future before moving the request
    let upgrade = hyper::upgrade::on(req);

    // Spawn the tunnel task
    tokio::spawn(async move {
        // Wait for the client to upgrade
        let client = match upgrade.await {
            Ok(upgraded) => upgraded,
            Err(e) => {
                tracing::error!("Upgrade failed: {}", e);
                return;
            }
        };

        if let Err(e) = tunnel_websocket(client, backend_addr, &path, &headers).await {
            tracing::error!("WebSocket tunnel error: {}", e);
        }
    });

    // Return 101 to client
    Ok(Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(UPGRADE, "websocket")
        .header(CONNECTION, "upgrade")
        .body(Full::new(Bytes::new()))
        .unwrap())
}

async fn tunnel_websocket(
    client: Upgraded,
    backend_addr: String,
    path: &str,
    headers: &hyper::http::HeaderMap,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let host = backend_addr.split(':').next().unwrap_or(&backend_addr);
    let port = backend_addr
        .split(':')
        .nth(1)
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(80);

    // Connect to backend
    let mut backend = tokio::net::TcpStream::connect((host, port)).await?;

    // Send upgrade request to backend
    let mut request = Vec::new();
    request.extend_from_slice(format!("GET {} HTTP/1.1\r\n", path).as_bytes());
    request.extend_from_slice(format!("Host: {}\r\n", host).as_bytes());

    for (name, value) in headers.iter() {
        request.extend_from_slice(
            format!("{}: {}\r\n", name.as_str(), value.to_str().unwrap_or("")).as_bytes(),
        );
    }
    request.extend_from_slice(b"\r\n");

    backend.write_all(&request).await?;
    backend.flush().await?;

    // Read response from backend
    let mut buf = [0u8; 4096];
    let n = backend.read(&mut buf).await?;

    if !buf[..n].windows(3).any(|w| w == b"101") {
        tracing::error!("Backend rejected WebSocket upgrade");
        return Err("Backend rejected WebSocket upgrade".into());
    }

    tracing::info!("WebSocket tunnel established: {}", path);

    // Tunnel between client and backend
    let mut client = TokioIo::new(client);
    let _ = copy_bidirectional(&mut client, &mut backend).await;

    Ok(())
}

fn is_websocket_request(req: &Request<Incoming>) -> bool {
    let headers = req.headers();
    let upgrade = headers
        .get(UPGRADE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("websocket"))
        .unwrap_or(false);

    let connection = headers
        .get(CONNECTION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_lowercase().contains("upgrade"))
        .unwrap_or(false);

    upgrade && connection
}