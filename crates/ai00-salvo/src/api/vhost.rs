use salvo::prelude::*;
use salvo::http::StatusCode;

use crate::models::{CreateVHostRequest, VHostConfig};
use crate::vhost::config::{VHostFileConfig, ServerBlock, SslConfig, RootConfig, ProxyConfig, ApiConfig};
use crate::AppState;

#[handler]
pub async fn list_vhosts(depot: &mut Depot, res: &mut Response) {
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhosts = state.vhosts.read().await.clone();
    res.render(Json(vhosts));
}

#[handler]
pub async fn create_vhost(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let body: CreateVHostRequest = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let should_auto_ssl = body.ssl_enabled && body.auto_ssl != Some(false) && body.acme_email.is_some();

    let root = if body.proxy_enabled {
        body.root.clone()
    } else {
        let auto_root = body.root.as_ref().and_then(|r| {
            let trimmed = r.trim();
            if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
        });
        Some(auto_root.unwrap_or_else(|| format!("./sites/{}", body.name)))
    };

    let vhost_id = format!("{}-0", body.name);
    let vhost = VHostConfig {
        id: vhost_id,
        name: body.name.clone(),
        enabled: true,
        listen: body.listen,
        server_name: body.server_name.clone(),
        root,
        index: vec!["index.html".to_string(), "index.htm".to_string()],
        try_files: true,
        proxy_enabled: body.proxy_enabled,
        upstream: body.upstream.clone(),
        ssl_enabled: body.ssl_enabled,
        ssl_port: if body.ssl_enabled { Some(443) } else { None },
        acme: should_auto_ssl,
        acme_email: body.acme_email.clone(),
        ssl_issuer: None,
        force_https: body.force_https.unwrap_or(false),
        cert_path: None,
        key_path: None,
        access_log: true,
        error_page_404: None,
        error_page_500: None,
        api_enabled: true,
        api_dir: "api".to_string(),
        api_dev_mode: false,
        api_cors_origins: vec![],
        api_timeout_secs: 30,
        api_memory_limit_mb: 16,
    };

    let _ = save_vhost_config(&state.config.vhost.config_dir, &vhost);

    let vhost_clone = vhost.clone();
    state.vhosts.write().await.push(vhost);

    if should_auto_ssl {
        let state_clone = state.clone();
        let vhost_clone2 = vhost_clone.clone();
        tokio::spawn(async move {
            if let Err(e) = run_acme_request(&state_clone, &vhost_clone2).await {
                tracing::warn!("Auto ACME failed for {}: {}", vhost_clone2.name, e);
            }
        });
    }

    res.render(Json(vhost_clone));
}

async fn run_acme_request(state: &AppState, vhost: &VHostConfig) -> anyhow::Result<()> {
    let email = vhost.acme_email.as_ref().ok_or_else(|| anyhow::anyhow!("no email"))?;
    let cert_dir = format!("{}/{}", state.config.vhost.ssl_dir, vhost.name);
    let cert_info = state
        .acme_manager
        .request_certificate(&vhost.server_name, email, std::path::Path::new(&cert_dir))
        .await?;

    let mut vhosts = state.vhosts.write().await;
    for v in vhosts.iter_mut() {
        if v.id == vhost.id {
            v.ssl_enabled = true;
            v.acme = true;
            v.ssl_issuer = Some(cert_info.issuer);
            v.cert_path = Some(format!("{}/cert.pem", cert_dir));
            v.key_path = Some(format!("{}/key.pem", cert_dir));
            let _ = update_vhost_ssl_config(&state.config.vhost.config_dir, v);
            break;
        }
    }
    drop(vhosts);
    state.tls_reload_notify.notify_one();
    Ok(())
}

#[handler]
pub async fn get_vhost(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhosts = state.vhosts.read().await;
    match vhosts.iter().find(|v| v.id == id) {
        Some(v) => res.render(Json(v.clone())),
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
        }
    }
}

#[handler]
pub async fn update_vhost(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let body: VHostConfig = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let mut vhosts = state.vhosts.write().await;
    let mut updated = false;
    for v in vhosts.iter_mut() {
        if v.id == id {
            *v = body.clone();
            let _ = save_vhost_config(&state.config.vhost.config_dir, &body);
            updated = true;
            break;
        }
    }

    if updated {
        res.render("VHost updated");
    } else {
        res.status_code(StatusCode::NOT_FOUND);
        res.render("VHost not found");
    }
}

fn save_vhost_config(config_dir: &str, vhost: &VHostConfig) -> anyhow::Result<()> {
    let file_name = sanitize_filename(&vhost.name);
    let config_path = format!("{}/{}.toml", config_dir, file_name);

    let file_config = VHostFileConfig {
        server: vec![ServerBlock {
            listen: vhost.listen,
            server_name: vhost.server_name.clone(),
            root: vhost.root.as_ref().map(|path| RootConfig {
                path: path.clone(),
                index: vhost.index.clone(),
                try_files: vhost.try_files,
            }),
            proxy: if vhost.proxy_enabled {
                vhost.upstream.as_ref().map(|upstream| ProxyConfig {
                    enabled: true,
                    upstream: upstream.clone(),
                })
            } else {
                None
            },
            ssl: if vhost.ssl_enabled {
                Some(SslConfig {
                    enabled: vhost.ssl_enabled,
                    port: vhost.ssl_port.unwrap_or(443),
                    acme: vhost.acme,
                    provider: vhost.ssl_issuer.as_ref().map(|_| "lets_encrypt".to_string()),
                    email: vhost.acme_email.clone(),
                    accept_tos: true,
                    domains: vhost.server_name.clone(),
                    force_https: vhost.force_https,
                    cert_path: vhost.cert_path.clone(),
                    key_path: vhost.key_path.clone(),
                })
            } else {
                None
            },
            access_log: None,
            error_page: None,
            rewrite: None,
            api: Some(ApiConfig {
                enabled: vhost.api_enabled,
                dir: vhost.api_dir.clone(),
                dev_mode: vhost.api_dev_mode,
                cors_origins: vhost.api_cors_origins.clone(),
                timeout_secs: Some(vhost.api_timeout_secs),
                memory_limit_mb: Some(vhost.api_memory_limit_mb),
            }),
        }],
    };

    let toml_str = toml::to_string_pretty(&file_config)?;
    std::fs::create_dir_all(config_dir)?;
    std::fs::write(&config_path, toml_str)?;
    Ok(())
}

#[handler]
pub async fn delete_vhost(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let mut vhosts = state.vhosts.write().await;
    let idx = vhosts.iter().position(|v| v.id == id);
    match idx {
        Some(i) => {
            let vhost = vhosts.remove(i);
            let file_name = sanitize_filename(&vhost.name);
            let config_path = format!("{}/{}.toml", state.config.vhost.config_dir, file_name);
            let _ = std::fs::remove_file(&config_path);
            let ssl_dir = format!("{}/{}", state.config.vhost.ssl_dir, vhost.name);
            let _ = std::fs::remove_dir_all(&ssl_dir);
            res.render("VHost deleted");
        }
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
        }
    }
}

#[handler]
pub async fn ssl_status(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhosts = state.vhosts.read().await;
    match vhosts.iter().find(|v| v.id == id) {
        Some(v) => {
            let cert_dir = format!("{}/{}", state.config.vhost.ssl_dir, v.name);
            let issued = crate::vhost::ssl::cert_exists(&cert_dir);
            let info = if issued {
                crate::vhost::ssl::read_cert_info(&cert_dir)
            } else {
                None
            };

            let issuer = info.as_ref().map(|i| i.issuer.clone())
                .or_else(|| v.ssl_issuer.clone());

            let status = crate::models::SslStatus {
                enabled: v.ssl_enabled,
                issued,
                issuer,
                domains: info.as_ref().map(|i| i.domains.clone()).unwrap_or_else(|| v.server_name.clone()),
                not_before: info.as_ref().and_then(|i| i.not_before.clone()),
                not_after: info.as_ref().and_then(|i| i.not_after.clone()),
                days_remaining: info.as_ref().and_then(|i| i.days_remaining),
            };
            res.render(Json(status));
        }
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ApplySslBody {
    pub email: Option<String>,
}

#[handler]
pub async fn apply_ssl(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let body: ApplySslBody = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            res.render("Invalid request body");
            return;
        }
    };

    let state = depot.obtain::<AppState>().cloned().unwrap();

    let vhost = {
        let vhosts = state.vhosts.read().await;
        vhosts.iter().find(|v| v.id == id).cloned()
    };

    let v = match vhost {
        Some(v) => v,
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let email = body.email.as_ref().or(v.acme_email.as_ref()).unwrap_or(&v.name);
    let cert_dir = format!("{}/{}", state.config.vhost.ssl_dir, v.name);

    match state.acme_manager.request_certificate(&v.server_name, email, std::path::Path::new(&cert_dir)).await {
        Ok(cert_info) => {
            let mut vhosts = state.vhosts.write().await;
            for vv in vhosts.iter_mut() {
                if vv.id == id {
                    vv.ssl_enabled = true;
                    vv.acme = true;
                    vv.ssl_issuer = Some(cert_info.issuer);
                    vv.cert_path = Some(format!("{}/cert.pem", cert_dir));
                    vv.key_path = Some(format!("{}/key.pem", cert_dir));
                    let _ = update_vhost_ssl_config(&state.config.vhost.config_dir, vv);
                    break;
                }
            }
            res.render("Let's Encrypt certificate applied successfully");
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(format!("ACME failed: {}", e));
        }
    }
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn update_vhost_ssl_config(config_dir: &str, vhost: &VHostConfig) -> anyhow::Result<()> {
    let file_name = sanitize_filename(&vhost.name);
    let config_path = format!("{}/{}.toml", config_dir, file_name);

    let content = std::fs::read_to_string(&config_path)?;
    let mut file_config: VHostFileConfig = toml::from_str(&content)?;

    if !file_config.server.is_empty() {
        file_config.server[0].ssl = Some(SslConfig {
            enabled: vhost.ssl_enabled,
            port: vhost.ssl_port.unwrap_or(443),
            acme: vhost.acme,
            provider: Some("lets_encrypt".to_string()),
            email: vhost.acme_email.clone(),
            accept_tos: true,
            domains: vhost.server_name.clone(),
            force_https: vhost.force_https,
            cert_path: vhost.cert_path.clone(),
            key_path: vhost.key_path.clone(),
        });
    }

    let toml_str = toml::to_string_pretty(&file_config)?;
    std::fs::write(&config_path, toml_str)?;
    Ok(())
}

#[handler]
pub async fn vhost_logs(req: &mut Request, depot: &mut Depot, res: &mut Response) {
    let id = req.param::<String>("id").unwrap_or_default();
    let tail: usize = req.query("tail").unwrap_or("100").parse().unwrap_or(100);
    let date: Option<String> = req.query("date").unwrap_or(None);

    let state = depot.obtain::<AppState>().cloned().unwrap();
    let vhosts = state.vhosts.read().await;
    let vhost = match vhosts.iter().find(|v| v.id == id) {
        Some(v) => v.clone(),
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render("VHost not found");
            return;
        }
    };

    let log_file = if let Some(ref d) = date {
        format!("{}/{}/access-{}.log", state.config.vhost.logs_dir, vhost.name, d)
    } else {
        let today = chrono::Utc::now().format("%Y-%m-%d");
        format!("{}/{}/access-{}.log", state.config.vhost.logs_dir, vhost.name, today)
    };

    let content = match std::fs::read_to_string(&log_file) {
        Ok(c) => c,
        Err(_) => {
            res.render(Json(crate::models::VHostLogs {
                lines: vec![],
                total: 0,
            }));
            return;
        }
    };

    let all_lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
    let total = all_lines.len();
    let lines = if tail < total {
        all_lines[total - tail..].to_vec()
    } else {
        all_lines
    };

    res.render(Json(crate::models::VHostLogs { lines, total }));
}
