use std::sync::Arc;

use chrono::Utc;
use dashmap::DashMap;

use crate::models::{ApiKey, ApiKeyStatus};
use crate::utils::{hash_password, verify_password};

#[derive(Clone)]
pub struct ApiKeyService {
    apikeys: Arc<DashMap<String, ApiKey>>,
}

impl ApiKeyService {
    pub fn new() -> Self {
        Self {
            apikeys: Arc::new(DashMap::new()),
        }
    }

    pub fn create(&self, name: &str, app_id: &str, permissions: Vec<String>) -> anyhow::Result<(ApiKey, String)> {
        let id = format!("ak_{}", cuid2::create_id());
        let plain_key = format!("ak_live_{}", cuid2::create_id());
        let key_hash = hash_password(&plain_key)?;

        let apikey = ApiKey {
            id: id.clone(),
            name: name.to_string(),
            key_hash,
            app_id: app_id.to_string(),
            permissions,
            status: ApiKeyStatus::Active,
            created_at: Utc::now(),
            last_used_at: None,
        };

        self.apikeys.insert(id, apikey.clone());

        Ok((apikey, plain_key))
    }

    pub fn verify(&self, plain_key: &str) -> Option<ApiKey> {
        for entry in self.apikeys.iter() {
            let apikey = entry.value();
            if apikey.status != ApiKeyStatus::Active {
                continue;
            }
            if verify_password(plain_key, &apikey.key_hash) {
                return Some(apikey.clone());
            }
        }
        None
    }

    pub fn has_permission(&self, apikey: &ApiKey, permission: &str) -> bool {
        apikey.permissions.iter().any(|p| {
            p == "*" || p == permission || {
                let parts: Vec<&str> = permission.split(':').collect();
                if parts.len() == 2 {
                    p == &format!("{}:*", parts[0])
                } else {
                    false
                }
            }
        })
    }

    pub fn revoke(&self, apikey_id: &str) -> anyhow::Result<()> {
        let mut entry = self.apikeys
            .get_mut(apikey_id)
            .ok_or_else(|| anyhow::anyhow!("API Key not found"))?;
        entry.status = ApiKeyStatus::Revoked;
        Ok(())
    }

    pub fn list_all(&self) -> Vec<ApiKey> {
        self.apikeys.iter().map(|e| e.clone()).collect()
    }

    pub fn list_by_app(&self, app_id: &str) -> Vec<ApiKey> {
        self.apikeys
            .iter()
            .filter(|e| e.app_id == app_id)
            .map(|e| e.clone())
            .collect()
    }

    pub fn touch(&self, apikey_id: &str) {
        if let Some(mut entry) = self.apikeys.get_mut(apikey_id) {
            entry.last_used_at = Some(Utc::now());
        }
    }

    pub fn get(&self, apikey_id: &str) -> Option<ApiKey> {
        self.apikeys.get(apikey_id).map(|e| e.clone())
    }

    pub fn insert_raw(&self, _id: String, key_hash: String, apikey: ApiKey) {
        let _ = key_hash;
        self.apikeys.insert(apikey.id.clone(), apikey);
    }
}
