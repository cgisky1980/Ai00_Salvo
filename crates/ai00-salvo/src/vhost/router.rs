use salvo::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use crate::models::VHostConfig;
use crate::vhost::access_log::{AccessLogEntry, VHostAccessLogger};
use crate::vhost::script_handler::ScriptHandler;
use crate::AppState;

#[handler]
pub async fn acme_challenge_handler(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let token = req.param::<String>("token").unwrap_or_default();
    tracing::info!("ACME challenge request: token={}", token);
    let state = match depot.obtain::<AppState>() {
        Ok(s) => s.clone(),
        Err(_) => {
            tracing::warn!("ACME challenge: AppState not found in depot");
            res.status_code(StatusCode::NOT_FOUND);
            return;
        }
    };
    match state.acme_manager.get_challenge_response(&token) {
        Some(response) => {
            tracing::info!("ACME challenge: responding for token={}", token);
            res.render(response);
        }
        None => {
            tracing::warn!("ACME challenge: no response found for token={}", token);
            res.status_code(StatusCode::NOT_FOUND);
        }
    }
}

pub fn build_vhost_router(vhosts: &[VHostConfig], sites_dir: &str, logs_dir: &str) -> Router {
    let mut router = Router::new();

    for vhost in vhosts {
        if !vhost.enabled {
            continue;
        }

        let mut site_router = Router::new();

        for domain in &vhost.server_name {
            site_router = site_router.filter(salvo::routing::filters::host(domain.clone()));
        }

        if vhost.force_https && vhost.ssl_enabled {
            let first_domain = vhost.server_name.first().cloned().unwrap_or_default();
            site_router = site_router.hoop(HttpsRedirectHoop::new(first_domain));
        }

        let access_logger = if vhost.access_log {
            Some(Arc::new(VHostAccessLogger::new(logs_dir, &vhost.name)))
        } else {
            None
        };

        if vhost.api_enabled {
            let vhost_root = if let Some(ref root) = vhost.root {
                if Path::new(root).is_absolute() {
                    Path::new(root).to_path_buf()
                } else {
                    Path::new(sites_dir).join(root)
                }
            } else {
                Path::new(sites_dir).join(&vhost.name)
            };
            let scripts_dir = vhost_root.join(vhost.api_dir.trim_matches('/'));
            let scripts = scan_api_scripts(&scripts_dir);
            let script_handler = ScriptHandler::new(
                vhost_root,
                vhost.api_dir.clone(),
                vhost.api_dev_mode,
                vhost.api_cors_origins.clone(),
                access_logger.clone(),
                vhost.api_timeout_secs,
                vhost.api_memory_limit_mb,
                vhost.api_enabled,
            );
            if scripts.is_empty() {
                site_router = site_router.push(
                    Router::with_path(format!("{}/{{**}}", vhost.api_dir.trim_matches('/')))
                        .goal(script_handler),
                );
            } else {
                for (route, _script_file) in &scripts {
                    let full_route = if route == "/" || route.is_empty() {
                        format!("{}/{{**}}", vhost.api_dir.trim_matches('/'))
                    } else {
                        format!("{}{}/{{**}}", vhost.api_dir.trim_matches('/'), route)
                    };
                    site_router = site_router.push(
                        Router::with_path(full_route).goal(script_handler.clone()),
                    );
                }
            }
        }

        if vhost.proxy_enabled {
            if let Some(ref upstream) = vhost.upstream {
                let proxy = crate::vhost::proxy::ProxyHandler::new(upstream.clone(), access_logger);
                site_router = site_router.push(Router::with_path("{**}").goal(proxy));
            }
        } else if let Some(ref root) = vhost.root {
            let root_path = if Path::new(root).is_absolute() {
                Path::new(root).to_path_buf()
            } else {
                Path::new(sites_dir).join(root)
            };
            let logger_clone = access_logger.clone();
            let static_dir = salvo::serve_static::StaticDir::new(root_path)
                .defaults(vhost.index.clone());
            let mut sub_router = Router::with_path("{**}").get(static_dir);
            if let Some(logger) = logger_clone {
                sub_router = sub_router.hoop(AccessLogHoop::new(logger));
            }
            site_router = site_router.push(sub_router);
        }

        router = router.push(site_router);
    }

    router
}

fn file_path_to_route(path: &Path) -> String {
    let stem = path.with_extension("");
    let route = format!("/{}", stem.display());
    let route = route.replace('\\', "/");

    if route == "/index" {
        "/".to_string()
    } else if route.ends_with("/index") {
        route[..route.len() - 6].to_string()
    } else {
        route
    }
}

fn scan_api_scripts(scripts_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut scripts = Vec::new();
    if let Ok(entries) = std::fs::read_dir(scripts_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scripts.extend(scan_api_scripts(&path));
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext == "ais" || ext == "aise" {
                    let rel = path.strip_prefix(scripts_dir).unwrap_or(&path);
                    let route = file_path_to_route(rel);
                    scripts.push((route, path));
                }
            }
        }
    }
    scripts
}

#[derive(Clone)]
struct HttpsRedirectHoop {
    domain: String,
}

impl HttpsRedirectHoop {
    fn new(domain: String) -> Self {
        Self { domain }
    }
}

#[salvo::async_trait]
impl salvo::Handler for HttpsRedirectHoop {
    async fn handle(&self, req: &mut Request, _depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        let scheme = req.uri().scheme().map(|s| s.as_str()).unwrap_or("http");
        tracing::info!("HttpsRedirectHoop: scheme={}, domain={}, path={}", scheme, self.domain, req.uri().path());
        if scheme == "http" || scheme == "ws" {
            let path = req.uri().path_and_query()
                .map(|p| p.as_str())
                .unwrap_or("/");
            let redirect_url = format!("https://{}{}", self.domain, path);
            tracing::info!("HttpsRedirectHoop: redirecting to {}", redirect_url);
            res.status_code(StatusCode::MOVED_PERMANENTLY);
            res.headers_mut().insert(
                salvo::http::HeaderName::from_static("location"),
                salvo::http::HeaderValue::from_str(&redirect_url).unwrap(),
            );
            return;
        }
        ctrl.call_next(req, _depot, res).await;
    }
}

#[derive(Clone)]
struct AccessLogHoop {
    logger: Arc<VHostAccessLogger>,
}

impl AccessLogHoop {
    fn new(logger: Arc<VHostAccessLogger>) -> Self {
        Self { logger }
    }
}

#[salvo::async_trait]
impl salvo::Handler for AccessLogHoop {
    async fn handle(&self, req: &mut Request, _depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {
        let start = Instant::now();
        let method = req.method().to_string();
        let path = req.uri().path().to_string();
        let host = req.header::<String>("host").unwrap_or_default();
        let client_ip = req.remote_addr().to_string();

        ctrl.call_next(req, _depot, res).await;

        let status_code = res.status_code.unwrap_or(StatusCode::OK);
        let status = status_code.as_u16();
        let duration = start.elapsed();
        let entry = AccessLogEntry {
            timestamp: chrono::Utc::now().to_rfc3339(),
            client_ip,
            method,
            path,
            status,
            body_size: 0,
            duration_ms: duration.as_millis() as u64,
            host,
        };
        self.logger.log(entry);
    }
}