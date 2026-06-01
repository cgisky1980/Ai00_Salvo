use chrono::Utc;
use dashmap::DashMap;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::models::{ManagedProcess, ProcessStatus, StartProcessRequest};

pub struct ProcessManager {
    processes: Arc<DashMap<String, Arc<Mutex<ManagedProcessHandle>>>>,
    log_retention: usize,
}

struct ManagedProcessHandle {
    process: ManagedProcess,
    child: Option<Child>,
}

impl ProcessManager {
    pub fn new(log_retention: usize) -> Self {
        Self {
            processes: Arc::new(DashMap::new()),
            log_retention,
        }
    }

    pub async fn start_process(&self, req: StartProcessRequest) -> anyhow::Result<ManagedProcess> {
        let id = Uuid::new_v4().to_string();
        let mut child = Command::new(&req.command)
            .args(&req.args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let process = ManagedProcess {
            id: id.clone(),
            name: req.name,
            command: req.command,
            pid,
            status: ProcessStatus::Running,
            cpu: 0.0,
            memory: 0,
            start_time: Some(Utc::now()),
            logs: Vec::new(),
        };

        let handle = Arc::new(Mutex::new(ManagedProcessHandle {
            process: process.clone(),
            child: Some(child),
        }));

        self.processes.insert(id.clone(), handle.clone());

        let processes = self.processes.clone();
        let log_retention = self.log_retention;
        let id_clone = id.clone();

        if let Some(stdout) = stdout {
            tokio::spawn(async move {
                let reader = BufReader::new(stdout);
                let mut lines = reader.lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Some(h) = processes.get(&id_clone) {
                        let mut h = h.lock().await;
                        h.process.logs.push(line);
                        if h.process.logs.len() > log_retention {
                            h.process.logs.remove(0);
                        }
                    }
                }
            });
        }

        if let Some(stderr) = stderr {
            let processes = self.processes.clone();
            let log_retention = self.log_retention;
            tokio::spawn(async move {
                let reader = BufReader::new(stderr);
                let mut lines = reader.lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Some(h) = processes.get(&id) {
                        let mut h = h.lock().await;
                        h.process.logs.push(format!("[ERR] {}", line));
                        if h.process.logs.len() > log_retention {
                            h.process.logs.remove(0);
                        }
                    }
                }
            });
        }

        Ok(process)
    }

    pub async fn stop_process(&self, id: &str) -> anyhow::Result<()> {
        if let Some(handle) = self.processes.get(id) {
            let mut h = handle.lock().await;
            if let Some(ref mut child) = h.child {
                child.kill().await.ok();
                h.process.status = ProcessStatus::Stopped;
            }
        }
        Ok(())
    }

    pub async fn remove_process(&self, id: &str) -> anyhow::Result<()> {
        if let Some((_, handle)) = self.processes.remove(id) {
            let mut h = handle.lock().await;
            if let Some(ref mut child) = h.child {
                child.kill().await.ok();
            }
        }
        Ok(())
    }

    pub async fn list_processes(&self) -> Vec<ManagedProcess> {
        let mut result = Vec::new();
        for entry in self.processes.iter() {
            let h = entry.value().lock().await;
            result.push(h.process.clone());
        }
        result
    }

    pub async fn get_logs(&self, id: &str) -> Vec<String> {
        if let Some(handle) = self.processes.get(id) {
            let h = handle.lock().await;
            h.process.logs.clone()
        } else {
            Vec::new()
        }
    }
}
