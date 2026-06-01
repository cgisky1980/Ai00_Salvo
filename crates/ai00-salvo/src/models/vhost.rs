use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VHostConfig {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub listen: u16,
    pub server_name: Vec<String>,
    pub root: Option<String>,
    pub index: Vec<String>,
    pub try_files: bool,
    pub proxy_enabled: bool,
    pub upstream: Option<String>,
    pub ssl_enabled: bool,
    pub ssl_port: Option<u16>,
    pub acme: bool,
    pub acme_email: Option<String>,
    pub ssl_issuer: Option<String>,
    pub force_https: bool,
    pub cert_path: Option<String>,
    pub key_path: Option<String>,
    pub access_log: bool,
    pub error_page_404: Option<String>,
    pub error_page_500: Option<String>,
    pub api_enabled: bool,
    pub api_dir: String,
    pub api_dev_mode: bool,
    pub api_cors_origins: Vec<String>,
    pub api_timeout_secs: u64,
    pub api_memory_limit_mb: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateVHostRequest {
    pub name: String,
    pub server_name: Vec<String>,
    pub listen: u16,
    pub root: Option<String>,
    pub proxy_enabled: bool,
    pub upstream: Option<String>,
    pub ssl_enabled: bool,
    pub acme_email: Option<String>,
    pub auto_ssl: Option<bool>,
    pub force_https: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApplySslRequest {
    pub mode: String,
    pub email: Option<String>,
    pub accept_tos: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SslStatus {
    pub enabled: bool,
    pub issued: bool,
    pub issuer: Option<String>,
    pub domains: Vec<String>,
    pub not_before: Option<String>,
    pub not_after: Option<String>,
    pub days_remaining: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VHostLogs {
    pub lines: Vec<String>,
    pub total: usize,
}
