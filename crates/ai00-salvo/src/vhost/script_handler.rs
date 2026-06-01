use std::path::PathBuf;
use std::sync::Arc;

use salvo::prelude::*;

use crate::vhost::access_log::{AccessLogEntry, VHostAccessLogger};
use crate::AppState;

const MAX_BODY_SIZE: u64 = 1024 * 1024;

#[derive(Clone)]
pub struct ScriptHandler {
    vhost_root: PathBuf,
    api_dir: String,
    dev_mode: bool,
    api_cors_origins: Vec<String>,
    access_logger: Option<Arc<VHostAccessLogger>>,
    timeout_secs: u64,
    memory_limit_mb: u64,
}

impl ScriptHandler {
    pub fn new(
        vhost_root: PathBuf,
        api_dir: String,
        dev_mode: bool,
        api_cors_origins: Vec<String>,
        access_logger: Option<Arc<VHostAccessLogger>>,
        timeout_secs: u64,
        memory_limit_mb: u64,
        api_enabled: bool,
    ) -> Self {
        if vhost_root.as_os_str().is_empty() && api_enabled {
            tracing::warn!(
                "ScriptHandler: api_enabled=true but vhost_root is empty. Script execution may be unsafe."
            );
        }
        Self {
            vhost_root,
            api_dir,
            dev_mode,
            api_cors_origins,
            access_logger,
            timeout_secs,
            memory_limit_mb,
        }
    }

    fn resolve_origin(&self, req: &Request) -> Option<String> {
        let origin = req.header::<String>("origin").unwrap_or_default();
        if origin.is_empty() {
            return None;
        }
        if self.api_cors_origins.is_empty() || self.api_cors_origins.contains(&origin) {
            Some(origin)
        } else {
            None
        }
    }

    fn inject_cors_headers(&self, req: &Request, res: &mut Response) {
        if let Some(origin) = self.resolve_origin(req) {
            res.headers_mut().insert(
                salvo::http::HeaderName::from_static("access-control-allow-origin"),
                salvo::http::HeaderValue::from_str(&origin).unwrap(),
            );
            res.headers_mut().insert(
                salvo::http::HeaderName::from_static("access-control-allow-methods"),
                salvo::http::HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"),
            );
            res.headers_mut().insert(
                salvo::http::HeaderName::from_static("access-control-allow-headers"),
                salvo::http::HeaderValue::from_static("*"),
            );
            res.headers_mut().insert(
                salvo::http::HeaderName::from_static("access-control-max-age"),
                salvo::http::HeaderValue::from_static("86400"),
            );
        }
    }

    fn find_script_file(&self, script_path: &str) -> Option<PathBuf> {
        let mut current = script_path.to_string();

        loop {
            let base = self.vhost_root.join(&current);

            let candidates: Vec<PathBuf> = if self.dev_mode {
                vec![
                    base.with_extension("aise"),
                    base.join("index.aise"),
                    base.with_extension("ais"),
                    base.join("index.ais"),
                ]
            } else {
                vec![
                    base.with_extension("aise"),
                    base.join("index.aise"),
                ]
            };

            for candidate in &candidates {
                if candidate.exists() {
                    return Some(candidate.clone());
                }
            }

            if let Some(pos) = current.rfind('/') {
                current.truncate(pos);
            } else {
                break;
            }
        }

        None
    }

    async fn execute_script(
        &self,
        script_file: &std::path::Path,
        req: &mut Request,
        depot: &mut Depot,
        res: &mut Response,
    ) {
        let state = match depot.obtain::<AppState>() {
            Ok(s) => s.clone(),
            Err(_) => {
                tracing::warn!("ScriptHandler: AppState not found in depot");
                res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                res.render(serde_json::json!({"error": "AppState not found"}).to_string());
                return;
            }
        };

        let ctx = match build_request_context(req, &self.vhost_root).await {
            Ok(ctx) => ctx,
            Err(()) => {
                res.status_code(StatusCode::PAYLOAD_TOO_LARGE);
                res.render(r#"{"error":"request body too large","max_size":1048576}"#);
                return;
            }
        };
        let script_path_str = script_file.to_string_lossy().to_string();

        match state.script_scheduler.execute(
            &script_path_str,
            ctx,
            Some(self.timeout_secs),
            Some(self.memory_limit_mb),
        ).await {
            Ok(result) => {
                if let Some(status) = result.res_status {
                    res.status_code(StatusCode::from_u16(status).unwrap_or(StatusCode::OK));
                }
                for (key, value) in &result.res_headers {
                    res.headers_mut().insert(
                        salvo::http::HeaderName::from_bytes(key.as_bytes()).unwrap(),
                        salvo::http::HeaderValue::from_str(value).unwrap(),
                    );
                }
                for (name, value, _opts) in &result.res_cookies {
                    let cookie_str = format!("{}={}; Path=/", name, value);
                    res.headers_mut().insert(
                        salvo::http::HeaderName::from_static("set-cookie"),
                        salvo::http::HeaderValue::from_str(&cookie_str).unwrap(),
                    );
                }
                let body = serde_json::to_string(&result).unwrap_or_default();
                res.headers_mut().insert(
                    salvo::http::HeaderName::from_static("content-type"),
                    salvo::http::HeaderValue::from_static("application/json"),
                );
                res.render(body);
            }
            Err(e) => {
                let err_msg = e.to_string();
                if err_msg.contains("timed out") {
                    tracing::warn!("Script execution timeout: {}", err_msg);
                    res.status_code(StatusCode::GATEWAY_TIMEOUT);
                } else if err_msg.contains("Actor") || err_msg.contains("channel closed") {
                    tracing::error!("Script actor failure: {}", err_msg);
                    res.status_code(StatusCode::SERVICE_UNAVAILABLE);
                } else {
                    tracing::error!("Script execution error: {}", err_msg);
                    res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
                }
                res.render(
                    serde_json::json!({"success": false, "error": err_msg}).to_string(),
                );
            }
        }
    }
}

#[salvo::async_trait]
impl salvo::Handler for ScriptHandler {
    async fn handle(
        &self,
        req: &mut Request,
        depot: &mut Depot,
        res: &mut Response,
        _ctrl: &mut FlowCtrl,
    ) {
        let start = std::time::Instant::now();
        let method = req.method().to_string();
        let path = req.uri().path().to_string();
        let host = req.header::<String>("host").unwrap_or_default();

        if req.method() == salvo::http::Method::OPTIONS {
            self.inject_cors_headers(req, res);
            res.status_code(StatusCode::NO_CONTENT);
            return;
        }

        self.inject_cors_headers(req, res);

        let api_prefix = format!("/{}/", self.api_dir.trim_matches('/'));
        let script_path = if path.starts_with(&api_prefix) {
            path[api_prefix.len()..].to_string()
        } else {
            let alt_prefix = format!("/{}", self.api_dir.trim_matches('/'));
            if path == alt_prefix {
                String::new()
            } else {
                tracing::warn!(
                    "ScriptHandler: path '{}' does not start with api_dir prefix '{}'",
                    path,
                    api_prefix
                );
                res.status_code(StatusCode::NOT_FOUND);
                return;
            }
        };

        let script_path = script_path.trim_matches('/');

        match self.find_script_file(script_path) {
            Some(script_file) => {
                let script_canonical = match script_file.canonicalize() {
                    Ok(p) => p,
                    Err(_) => {
                        res.status_code(StatusCode::NOT_FOUND);
                        return;
                    }
                };
                let root_canonical = match self.vhost_root.canonicalize() {
                    Ok(p) => p,
                    Err(_) => {
                        res.status_code(StatusCode::NOT_FOUND);
                        return;
                    }
                };
                if !script_canonical.starts_with(&root_canonical) {
                    res.status_code(StatusCode::NOT_FOUND);
                    return;
                }
                self.execute_script(&script_file, req, depot, res).await;
            }
            None => {
                res.status_code(StatusCode::NOT_FOUND);
                res.render(
                    serde_json::json!({"error": "script not found", "path": script_path})
                        .to_string(),
                );
            }
        }

        if let Some(ref logger) = self.access_logger {
            let duration = start.elapsed();
            let status = res.status_code.unwrap_or(StatusCode::OK).as_u16();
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
    }
}

async fn build_request_context(req: &mut Request, host_root: &std::path::Path) -> Result<ai00_script::actor::RequestContext, ()> {
    if let Some(len_str) = req.headers().get("content-length") {
        if let Ok(len) = len_str.to_str().unwrap_or("0").parse::<u64>() {
            if len > MAX_BODY_SIZE {
                return Err(());
            }
        }
    }

    let method = req.method().to_string();
    let path = req.uri().path().to_string();
    let remote_addr = req.remote_addr().to_string();

    let query: std::collections::HashMap<String, String> = req
        .uri()
        .query()
        .map(|q| {
            q.split('&')
                .filter_map(|p| {
                    let mut parts = p.splitn(2, '=');
                    let key = parts.next().unwrap_or("").to_string();
                    let val = parts.next().unwrap_or("").to_string();
                    if key.is_empty() {
                        None
                    } else {
                        Some((key, val))
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let headers: std::collections::HashMap<String, String> = req
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_string(),
                v.to_str().unwrap_or("").to_string(),
            )
        })
        .collect();

    let cookies: std::collections::HashMap<String, String> = req
        .header::<String>("cookie")
        .unwrap_or_default()
        .split(';')
        .filter_map(|c| {
            let c = c.trim();
            let mut parts = c.splitn(2, '=');
            let key = parts.next().unwrap_or("").trim().to_string();
            let val = parts.next().unwrap_or("").trim().to_string();
            if key.is_empty() {
                None
            } else {
                Some((key, val))
            }
        })
        .collect();

    let (body_json, body_raw) = {
        let content_type = req
            .header::<String>("content-type")
            .unwrap_or_default()
            .to_lowercase();
        let bytes = req.payload().await.map(|b| b.to_vec()).unwrap_or_default();
        if content_type.contains("application/json") {
            (
                serde_json::from_slice(&bytes).ok(),
                Some(String::from_utf8_lossy(&bytes).to_string()),
            )
        } else if !bytes.is_empty() {
            (None, Some(String::from_utf8_lossy(&bytes).to_string()))
        } else {
            (None, None)
        }
    };

    Ok(ai00_script::actor::RequestContext {
        method,
        path,
        query,
        headers,
        body_json,
        body_raw,
        cookies,
        params: std::collections::HashMap::new(),
        host_root: host_root.to_path_buf(),
        remote_addr,
    })
}