use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    pub level: String,
    pub console: bool,
    pub console_color: bool,
    pub file_enabled: bool,
    pub file_dir: String,
    pub file_rotation: String,
    #[serde(default = "default_retention_days")]
    pub file_retention_days: u32,
    pub access_log_enabled: bool,
    pub access_log_dir: String,
    pub vhost_access_logs: bool,
    pub json_format: bool,
    #[serde(default = "default_max_log_size")]
    pub max_log_size_gb: Option<u32>,
}

fn default_retention_days() -> u32 {
    7
}
fn default_max_log_size() -> Option<u32> {
    Some(1)
}