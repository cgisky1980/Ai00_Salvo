use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct ManagedProcess {
    pub id: String,
    pub name: String,
    pub command: String,
    pub pid: Option<u32>,
    pub status: ProcessStatus,
    pub cpu: f32,
    pub memory: u64,
    pub start_time: Option<DateTime<Utc>>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ProcessStatus {
    Running,
    Stopped,
    Error,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartProcessRequest {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
}
