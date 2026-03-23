use std::sync::Arc;

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::header::HOST;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;

use crate::backend::Backend;
use crate::balancer::LoadBalancer;

#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error("No healthy backend available")]
    NoBackend,
    #[error("Connection failed: {0}")]
    ConnectionFailed(String),
    #[error("Request failed: {0}")]
    RequestFailed(String),
}

pub struct Proxy {
    balancer: Arc<LoadBalancer>,
}

impl Proxy {
    pub fn new(balancer: Arc<LoadBalancer>) -> Self {
        Self { balancer }
    }

    pub async fn forward(
        &self,
        req: Request<Incoming>,
    ) -> Result<Response<Full<Bytes>>, ProxyError> {
        let backend = self.balancer.select().ok_or(ProxyError::NoBackend)?;
        backend.inc_connections();

        let result = self.forward_to_backend(&backend, req).await;

        backend.dec_connections();
        if result.is_err() {
            backend.record_failure();
        }

        result
    }

    async fn forward_to_backend(
        &self,
        backend: &Arc<Backend>,
        req: Request<Incoming>,
    ) -> Result<Response<Full<Bytes>>, ProxyError> {
        let (parts, body) = req.into_parts();

        let uri = &parts.uri;
        let path = uri
            .path_and_query()
            .map(|pq| pq.as_str())
            .unwrap_or(uri.path());

        let backend_uri: hyper::Uri = match format!("http://{}{}", backend.address, path).parse() {
            Ok(u) => u,
            Err(e) => return Err(ProxyError::RequestFailed(e.to_string())),
        };

        let host = backend_uri
            .host()
            .ok_or_else(|| ProxyError::RequestFailed("No host".into()))?;
        let port = backend_uri.port_u16().unwrap_or(80);

        let stream = TcpStream::connect((host, port))
            .await
            .map_err(|e| ProxyError::ConnectionFailed(e.to_string()))?;

        let io = TokioIo::new(stream);

        let (mut sender, conn) = hyper::client::conn::http1::Builder::new()
            .handshake(io)
            .await
            .map_err(|e: hyper::Error| ProxyError::RequestFailed(e.to_string()))?;

        tokio::spawn(async move {
            let _ = conn.await;
        });

        let body = body
            .collect()
            .await
            .map_err(|e| ProxyError::RequestFailed(e.to_string()))?
            .to_bytes();

        let path_and_query = backend_uri
            .path_and_query()
            .map(|pq| pq.as_str())
            .unwrap_or("/");

        let mut new_req = Request::builder()
            .method(parts.method.clone())
            .uri(path_and_query)
            .version(parts.version);

        for (name, value) in parts.headers.iter() {
            if name != HOST {
                new_req = new_req.header(name, value);
            }
        }

        let new_req = new_req
            .header(HOST, host)
            .body(Full::new(body))
            .map_err(|e| ProxyError::RequestFailed(e.to_string()))?;

        let response = sender
            .send_request(new_req)
            .await
            .map_err(|e: hyper::Error| ProxyError::RequestFailed(e.to_string()))?;

        let (parts, body) = response.into_parts();
        let body = body
            .collect()
            .await
            .map_err(|e| ProxyError::RequestFailed(e.to_string()))?
            .to_bytes();

        let mut builder = Response::builder()
            .status(parts.status)
            .version(parts.version);

        for (name, value) in parts.headers.iter() {
            builder = builder.header(name, value);
        }

        builder
            .body(Full::new(body))
            .map_err(|e| ProxyError::RequestFailed(e.to_string()))
    }
}