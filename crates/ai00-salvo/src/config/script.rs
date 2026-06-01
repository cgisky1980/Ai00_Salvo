use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptSection {
    pub scripts_dir: String,
    pub modules_dir: String,
    pub timeout_secs: u64,
    pub js_memory_limit_mb: u64,
    pub enable_shell: bool,
    #[serde(default)]
    pub rate_limit: ai00_script::RateLimitConfig,
    #[serde(default)]
    pub metrics: ai00_script::MetricsConfig,
    pub databases: Vec<ai00_script::DatabaseConfig>,
}

impl Default for ScriptSection {
    fn default() -> Self {
        Self {
            scripts_dir: "plugins".to_string(),
            modules_dir: "modules".to_string(),
            timeout_secs: 30,
            js_memory_limit_mb: 128,
            enable_shell: false,
            rate_limit: Default::default(),
            metrics: Default::default(),
            databases: Vec::new(),
        }
    }
}