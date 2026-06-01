use std::fs::OpenOptions;
use std::io::Write;

use chrono::Utc;

pub struct VHostAccessLogger {
    log_dir: String,
    vhost_name: String,
}

impl VHostAccessLogger {
    pub fn new(log_dir: &str, vhost_name: &str) -> Self {
        Self {
            log_dir: log_dir.to_string(),
            vhost_name: vhost_name.to_string(),
        }
    }

    fn log_path(&self) -> String {
        let today = Utc::now().format("%Y-%m-%d");
        format!("{}/{}/access-{}.log", self.log_dir, self.vhost_name, today)
    }

    pub fn log(&self, entry: AccessLogEntry) {
        let path = self.log_path();
        let dir = std::path::Path::new(&path).parent().unwrap();
        let _ = std::fs::create_dir_all(dir);

        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(
                file,
                "{} {} {} {} {} {} {} {:?}",
                entry.timestamp,
                entry.client_ip,
                entry.method,
                entry.path,
                entry.status,
                entry.body_size,
                entry.duration_ms,
                entry.host,
            );
        }
    }
}

#[derive(Debug, Clone)]
pub struct AccessLogEntry {
    pub timestamp: String,
    pub client_ip: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub body_size: usize,
    pub duration_ms: u64,
    pub host: String,
}