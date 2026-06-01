use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RbacConfig {
    pub roles: Vec<RoleDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleDef {
    pub name: String,
    pub permissions: Vec<String>,
}

pub struct RbacEngine {
    roles: HashMap<String, Vec<String>>,
}

impl RbacEngine {
    pub fn from_config(config: RbacConfig) -> Self {
        let mut roles = HashMap::new();
        for role in config.roles {
            roles.insert(role.name, role.permissions);
        }
        Self { roles }
    }

    pub fn has_permission(&self, role: &str, permission: &str) -> bool {
        match self.roles.get(role) {
            Some(perms) => perms.iter().any(|p| p == "*" || p == permission),
            None => false,
        }
    }

    pub fn can_access(&self, role: &str, resource: &str, action: &str) -> bool {
        let permission = format!("{}:{}", resource, action);
        self.has_permission(role, &permission)
    }
}
