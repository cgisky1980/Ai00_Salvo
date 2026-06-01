use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize)]
pub struct SendEmailRequest {
    pub email: String,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SendEmailResponse {
    pub sent: bool,
}
