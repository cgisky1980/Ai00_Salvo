mod admin;
mod jwt;
mod log;
mod manager;
mod script;
mod server;
mod vhost_global;

pub use admin::AdminSection;
pub use jwt::JwtConfig;
pub use log::LogConfig;
pub use manager::ManagerSection;
pub use script::ScriptSection;
pub use server::ServerSection;
pub use vhost_global::VHostGlobalConfig;

use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub server: ServerSection,
    pub admin: AdminSection,
    pub manager: ManagerSection,
    pub log: LogConfig,
    pub jwt: JwtConfig,
    pub vhost: VHostGlobalConfig,
    pub script: ScriptSection,
}

impl ServerConfig {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let content = fs::read_to_string(path)?;
        let config: ServerConfig = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save(&self, path: &str) -> anyhow::Result<()> {
        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }
}