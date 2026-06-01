use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing)]
    pub key_hash: String,
    pub app_id: String,
    pub permissions: Vec<String>,
    pub status: ApiKeyStatus,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ApiKeyStatus {
    Active,
    Revoked,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub app_id: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiKeyResponse {
    pub id: String,
    pub name: String,
    pub app_id: String,
    pub permissions: Vec<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateApiKeyResponse {
    pub id: String,
    pub name: String,
    pub app_id: String,
    pub permissions: Vec<String>,
    #[serde(rename = "key")]
    pub plain_key: String,
    pub created_at: DateTime<Utc>,
}

impl From<&ApiKey> for ApiKeyResponse {
    fn from(k: &ApiKey) -> Self {
        Self {
            id: k.id.clone(),
            name: k.name.clone(),
            app_id: k.app_id.clone(),
            permissions: k.permissions.clone(),
            status: match k.status {
                ApiKeyStatus::Active => "active".to_string(),
                ApiKeyStatus::Revoked => "revoked".to_string(),
            },
            created_at: k.created_at,
            last_used_at: k.last_used_at,
        }
    }
}

pub struct ApiKeyPermission;

impl ApiKeyPermission {
    pub const USERS_REGISTER: &str = "users:register";
    pub const USERS_DELETE: &str = "users:delete";
    pub const USERS_LIST: &str = "users:list";
    pub const USERS_GET: &str = "users:get";
    pub const VERIFY_SEND: &str = "verify:send";
    pub const VERIFY_CHECK: &str = "verify:check";
    pub const EMAIL_SEND: &str = "email:send";
    pub const ADMIN_APIKEY_CREATE: &str = "admin:apikey:create";
    pub const ADMIN_APIKEY_REVOKE: &str = "admin:apikey:revoke";
    pub const ADMIN_APIKEY_LIST: &str = "admin:apikey:list";
}
