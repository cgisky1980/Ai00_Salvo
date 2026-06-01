use std::path::Path;
use tokio::fs;

use crate::models::VHostConfig;
use crate::vhost::config::VHostFileConfig;

pub struct VHostLoader;

impl VHostLoader {
    pub async fn load_from_dir(dir: &str) -> Vec<VHostConfig> {
        let mut vhosts = Vec::new();
        let path = Path::new(dir);

        if !path.exists() {
            return vhosts;
        }

        if let Ok(mut entries) = fs::read_dir(path).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                    if let Ok(content) = fs::read_to_string(&path).await {
                        if let Ok(config) = toml::from_str::<VHostFileConfig>(&content) {
                            for (idx, server) in config.server.iter().enumerate() {
                                let file_stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                                let id = format!("{}-{}", file_stem, idx);
                                vhosts.push(VHostConfig {
                                    id,
                                    name: file_stem,
                                    enabled: true,
                                    listen: server.listen,
                                    server_name: server.server_name.clone(),
                                    root: server.root.as_ref().map(|r| r.path.clone()),
                                    index: server
                                        .root
                                        .as_ref()
                                        .map(|r| r.index.clone())
                                        .unwrap_or_else(|| {
                                            vec!["index.html".to_string(), "index.htm".to_string()]
                                        }),
                                    try_files: server.root.as_ref().map(|r| r.try_files).unwrap_or(true),
                                    proxy_enabled: server.proxy.as_ref().map(|p| p.enabled).unwrap_or(false),
                                    upstream: server.proxy.as_ref().map(|p| p.upstream.clone()),
                                    ssl_enabled: server.ssl.as_ref().map(|s| s.enabled).unwrap_or(false),
                                    ssl_port: server.ssl.as_ref().map(|s| s.port),
                                    acme: server.ssl.as_ref().map(|s| s.acme).unwrap_or(false),
                                    acme_email: server.ssl.as_ref().and_then(|s| s.email.clone()),
                                    ssl_issuer: server.ssl.as_ref().and_then(|s| {
                                        if s.acme { Some("Let's Encrypt".to_string()) } else { None }
                                    }),
                                    force_https: server.ssl.as_ref().map(|s| s.force_https).unwrap_or(false),
                                    cert_path: server.ssl.as_ref().and_then(|s| s.cert_path.clone()),
                                    key_path: server.ssl.as_ref().and_then(|s| s.key_path.clone()),
                                    access_log: server.access_log.as_ref().map(|a| a.enabled).unwrap_or(true),
                                    error_page_404: server.error_page.as_ref().and_then(|e| e.error_404.clone()),
                                    error_page_500: server.error_page.as_ref().and_then(|e| e.error_500.clone()),
                                    api_enabled: server.api.as_ref().map(|a| a.enabled).unwrap_or(true),
                                    api_dir: server.api.as_ref().map(|a| a.dir.clone()).unwrap_or_else(|| "api".to_string()),
                                    api_dev_mode: server.api.as_ref().map(|a| a.dev_mode).unwrap_or(false),
                                    api_cors_origins: server.api.as_ref().map(|a| a.cors_origins.clone()).unwrap_or_default(),
                                    api_timeout_secs: server.api.as_ref().and_then(|a| a.timeout_secs).unwrap_or(30),
                                    api_memory_limit_mb: server.api.as_ref().and_then(|a| a.memory_limit_mb).unwrap_or(16),
                                });
                            }
                        }
                    }
                }
            }
        }

        vhosts
    }
}
