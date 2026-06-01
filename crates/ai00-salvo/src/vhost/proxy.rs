use salvo::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use reqwest::Client;
use salvo::websocket::Message as WsMsg;
use salvo::websocket::WebSocketUpgrade;
use tokio_tungstenite::tungstenite::Message as TMsg;

use crate::vhost::access_log::{AccessLogEntry, VHostAccessLogger};

const HOP_BY_HOP_HEADERS: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

const HEALTH_CHECK_INTERVAL_SECS: u64 = 30;
const HEALTH_CHECK_TIMEOUT_SECS: u64 = 5;

pub struct ProxyHandler {
    upstream: String,
    logger: Option<Arc<VHostAccessLogger>>,
    client: Client,
    healthy: Arc<AtomicBool>,
}

impl ProxyHandler {
    pub fn new(upstream: String, logger: Option<Arc<VHostAccessLogger>>) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .pool_max_idle_per_host(10)
            .build()
            .expect("Failed to create proxy HTTP client");
        let healthy = Arc::new(AtomicBool::new(true));
        let healthy_clone = healthy.clone();
        let upstream_clone = upstream.clone();

        tokio::spawn(async move {
            let health_client = Client::builder()
                .timeout(std::time::Duration::from_secs(HEALTH_CHECK_TIMEOUT_SECS))
                .build()
                .expect("Failed to create health check client");
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(HEALTH_CHECK_INTERVAL_SECS)).await;
                let url = format!("{}/", upstream_clone.trim_end_matches('/'));
                let was_healthy = healthy_clone.load(Ordering::Relaxed);
                match health_client.head(&url).send().await {
                    Ok(resp) => {
                        let is_ok = resp.status().is_success() || resp.status().is_redirection();
                        if !was_healthy && is_ok {
                            tracing::info!("Upstream {} is healthy again", upstream_clone);
                        }
                        healthy_clone.store(is_ok, Ordering::Relaxed);
                    }
                    Err(_) => {
                        if was_healthy {
                            tracing::warn!("Upstream {} is unreachable", upstream_clone);
                        }
                        healthy_clone.store(false, Ordering::Relaxed);
                    }
                }
            }
        });

        Self { upstream, logger, client, healthy }
    }
}

#[salvo::async_trait]
impl salvo::Handler for ProxyHandler {
    async fn handle(&self, req: &mut Request, depot: &mut Depot, res: &mut Response, _ctrl: &mut FlowCtrl) {
        let start = std::time::Instant::now();
        let method = req.method().to_string();
        let path = req.uri().path().to_string();
        let host = req.header::<String>("host").unwrap_or_default();

        if !self.healthy.load(Ordering::Relaxed) {
            res.status_code(StatusCode::SERVICE_UNAVAILABLE);
            res.render("Upstream service unavailable");
            return;
        }

        let is_ws = req.header::<String>("upgrade")
            .map(|v| v.to_lowercase() == "websocket")
            .unwrap_or(false);

        let result = if is_ws {
            proxy_ws_impl(req, res, &self.upstream).await
        } else {
            proxy_http_impl(req, &self.upstream, res, &self.client).await
        };

        if let Some(ref logger) = self.logger {
            let duration = start.elapsed();
            let status = if result.is_ok() { 200u16 } else { 502u16 };
            let entry = AccessLogEntry {
                timestamp: chrono::Utc::now().to_rfc3339(),
                client_ip: req.remote_addr().to_string(),
                method,
                path,
                status,
                body_size: 0,
                duration_ms: duration.as_millis() as u64,
                host,
            };
            logger.log(entry);
        }

        if let Err(e) = result {
            tracing::warn!("Proxy error: {}", e);
            res.status_code(StatusCode::BAD_GATEWAY);
            res.render(format!("Proxy error: {}", e));
        }
    }
}

async fn proxy_http_impl(req: &mut Request, upstream: &str, res: &mut Response, client: &Client) -> anyhow::Result<()> {
    let uri_path = req.uri().path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");
    let target_url = format!("{}{}", upstream.trim_end_matches('/'), uri_path);

    let method = req.method().clone();
    let mut req_builder = client.request(method, &target_url);

    for (key, value) in req.headers() {
        let key_str = key.as_str().to_lowercase();
        if HOP_BY_HOP_HEADERS.contains(&key_str.as_str()) {
            continue;
        }
        if key_str == "host" {
            continue;
        }
        req_builder = req_builder.header(key.as_str(), value.as_bytes());
    }

    if let Some(host) = req.header::<String>("host") {
        req_builder = req_builder.header("x-forwarded-host", &host);
    }
    req_builder = req_builder.header("x-forwarded-for", "127.0.0.1");
    req_builder = req_builder.header("x-forwarded-proto", "https");

    let body_bytes = req.payload().await.map(|b| b.to_vec()).unwrap_or_default();
    if !body_bytes.is_empty() {
        req_builder = req_builder.body(body_bytes);
    }

    let upstream_resp = req_builder.send().await?;
    let status = upstream_resp.status();

    let resp_headers = upstream_resp.headers().clone();
    for (key, value) in &resp_headers {
        let key_str = key.as_str().to_lowercase();
        if HOP_BY_HOP_HEADERS.contains(&key_str.as_str()) {
            continue;
        }
        if let Ok(v) = value.to_str() {
            if let Ok(n) = salvo::http::HeaderName::from_bytes(key.as_str().as_bytes()) {
                if let Ok(hv) = salvo::http::HeaderValue::from_str(v) {
                    res.headers_mut().insert(n, hv);
                }
            }
        }
    }

    res.status_code(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK));
    let body = upstream_resp.bytes().await?;
    res.write_body(body.to_vec())?;
    Ok(())
}

async fn proxy_ws_impl(req: &mut Request, res: &mut Response, upstream: &str) -> anyhow::Result<()> {
    use futures_util::{SinkExt, StreamExt};

    let ws_url = upstream
        .replace("http://", "ws://")
        .replace("https://", "wss://");
    let uri_path = req.uri().path_and_query()
        .map(|p| p.as_str())
        .unwrap_or("/");
    let target_url = format!("{}{}", ws_url.trim_end_matches('/'), uri_path);

    let (upstream_ws, _) = tokio_tungstenite::connect_async(&target_url).await?;
    let (mut upstream_write, mut upstream_read) = upstream_ws.split();

    WebSocketUpgrade::new()
        .upgrade(req, res, move |client_ws| async move {
            let (mut client_write, mut client_read) = client_ws.split();

            let upstream_to_client = tokio::spawn(async move {
                while let Some(msg) = upstream_read.next().await {
                    match msg {
                        Ok(TMsg::Text(text)) => {
                            if client_write.send(WsMsg::text(text)).await.is_err() {
                                break;
                            }
                        }
                        Ok(TMsg::Binary(data)) => {
                            if client_write.send(WsMsg::binary(data)).await.is_err() {
                                break;
                            }
                        }
                        Ok(TMsg::Ping(data)) => {
                            if client_write.send(WsMsg::pong(data)).await.is_err() {
                                break;
                            }
                        }
                        Ok(TMsg::Pong(_)) => {}
                        Ok(TMsg::Close(_)) => break,
                        Ok(TMsg::Frame(_)) => {}
                        Err(_) => break,
                    }
                }
            });

            let client_to_upstream = tokio::spawn(async move {
                while let Some(msg) = client_read.next().await {
                    match msg {
                        Ok(ref m) if m.is_text() => {
                            let text = m.as_str().unwrap_or("").to_string();
                            if upstream_write.send(TMsg::Text(text)).await.is_err() {
                                break;
                            }
                        }
                        Ok(ref m) if m.is_binary() => {
                            let data = m.as_bytes().to_vec();
                            if upstream_write.send(TMsg::Binary(data)).await.is_err() {
                                break;
                            }
                        }
                        Ok(ref m) if m.is_ping() => {
                            let data = m.as_bytes().to_vec();
                            if upstream_write.send(TMsg::Pong(data)).await.is_err() {
                                break;
                            }
                        }
                        Ok(ref m) if m.is_pong() => {}
                        Ok(ref m) if m.is_close() => break,
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            });

            tokio::select! {
                _ = upstream_to_client => {}
                _ = client_to_upstream => {}
            }
        })
        .await?;

    Ok(())
}