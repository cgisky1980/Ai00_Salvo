use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminSection {
    pub host: String,
    pub port: u16,
    pub path_prefix: String,
    #[serde(default = "default_cors_origins")]
    pub cors_origins: Vec<String>,
    #[serde(default)]
    pub allow_registration: bool,
}

fn default_cors_origins() -> Vec<String> {
    vec!["http://localhost:8088".to_string()]
}