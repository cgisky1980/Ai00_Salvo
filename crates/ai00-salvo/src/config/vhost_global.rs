use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VHostGlobalConfig {
    pub config_dir: String,
    pub sites_dir: String,
    pub ssl_dir: String,
    pub logs_dir: String,
    pub default_server: String,
    pub auto_reload: bool,
}