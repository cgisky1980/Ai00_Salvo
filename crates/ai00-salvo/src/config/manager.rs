use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerSection {
    pub process_log_retention: usize,
    pub system_metrics_interval: u64,
    pub auto_restart: bool,
    #[serde(default)]
    pub initial_admin_password: Option<String>,
}