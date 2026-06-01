use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub server: ServerConfig,
    pub smtp: SmtpConfig,
    pub auth: AuthSection,
    #[serde(default)]
    pub email_templates: HashMap<String, EmailTemplate>,
    pub initial_admin_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from: String,
    pub tls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthSection {
    pub enable_email_verification: bool,
    pub verify_code_ttl: u64,
    pub resend_cooldown: u64,
    pub code_max_attempts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailTemplate {
    pub subject: String,
    pub body: String,
}

impl AuthConfig {
    pub fn load<P: AsRef<Path>>(path: P) -> anyhow::Result<Self> {
        let content = fs::read_to_string(path)?;
        let config: AuthConfig = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn get_template(&self, name: &str) -> Option<&EmailTemplate> {
        self.email_templates.get(name)
    }
}

impl Default for AuthSection {
    fn default() -> Self {
        Self {
            enable_email_verification: true,
            verify_code_ttl: 300,
            resend_cooldown: 60,
            code_max_attempts: 5,
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
        }
    }
}
