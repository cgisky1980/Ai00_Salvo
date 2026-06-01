use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VHostFileConfig {
    pub server: Vec<ServerBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerBlock {
    pub listen: u16,
    pub server_name: Vec<String>,
    pub root: Option<RootConfig>,
    pub proxy: Option<ProxyConfig>,
    pub ssl: Option<SslConfig>,
    pub access_log: Option<AccessLogConfig>,
    pub error_page: Option<ErrorPageConfig>,
    pub rewrite: Option<RewriteConfig>,
    pub api: Option<ApiConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootConfig {
    pub path: String,
    pub index: Vec<String>,
    pub try_files: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub enabled: bool,
    pub upstream: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SslConfig {
    pub enabled: bool,
    pub port: u16,
    pub acme: bool,
    pub provider: Option<String>,
    pub email: Option<String>,
    #[serde(default)]
    pub accept_tos: bool,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub force_https: bool,
    pub cert_path: Option<String>,
    pub key_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessLogConfig {
    pub enabled: bool,
    pub path: String,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorPageConfig {
    #[serde(rename = "404")]
    pub error_404: Option<String>,
    #[serde(rename = "500")]
    pub error_500: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewriteConfig {
    pub rules: Vec<RewriteRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewriteRule {
    pub from: String,
    pub to: String,
    pub code: u16,
    pub regex: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConfig {
    pub enabled: bool,
    pub dir: String,
    pub dev_mode: bool,
    pub cors_origins: Vec<String>,
    pub timeout_secs: Option<u64>,
    pub memory_limit_mb: Option<u64>,
}
