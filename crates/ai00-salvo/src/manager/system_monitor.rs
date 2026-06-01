use chrono::Utc;
use std::sync::Arc;
use sysinfo::{Disks, Networks, System};
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};

use crate::models::SystemMetrics;

pub struct SystemMonitor {
    system: Arc<RwLock<System>>,
    metrics: Arc<RwLock<Vec<SystemMetrics>>>,
    max_history: usize,
}

impl SystemMonitor {
    pub fn new(max_history: usize) -> Self {
        Self {
            system: Arc::new(RwLock::new(System::new_all())),
            metrics: Arc::new(RwLock::new(Vec::new())),
            max_history,
        }
    }

    pub async fn start(&self, interval_secs: u64) {
        let system = self.system.clone();
        let metrics = self.metrics.clone();
        let max_history = self.max_history;

        tokio::spawn(async move {
            let mut ticker = interval(Duration::from_secs(interval_secs));
            loop {
                ticker.tick().await;
                let mut sys = system.write().await;
                sys.refresh_all();

                let cpu_percent = sys.global_cpu_usage();
                let memory_used = sys.used_memory();
                let memory_total = sys.total_memory();

                let disks = Disks::new_with_refreshed_list();
                let mut disk_used = 0u64;
                let mut disk_total = 0u64;
                for disk in &disks {
                    disk_used += disk.available_space();
                    disk_total += disk.total_space();
                }

                let networks = Networks::new_with_refreshed_list();
                let mut network_rx = 0u64;
                let mut network_tx = 0u64;
                for (_, network) in &networks {
                    network_rx += network.total_received();
                    network_tx += network.total_transmitted();
                }

                let metric = SystemMetrics {
                    cpu_percent,
                    memory_used,
                    memory_total,
                    disk_used,
                    disk_total,
                    network_rx,
                    network_tx,
                    timestamp: Utc::now().timestamp(),
                };

                let mut m = metrics.write().await;
                m.push(metric);
                if m.len() > max_history {
                    m.remove(0);
                }
            }
        });
    }

    pub async fn get_info(&self) -> crate::models::SystemInfo {
        let sys = self.system.read().await;
        let hostname = System::host_name().unwrap_or_default();
        let os = System::name().unwrap_or_default();
        let os_version = System::os_version().unwrap_or_default();
        let cpu_count = sys.cpus().len();
        let cpu_brand = sys.cpus().first().map(|c| c.brand().to_string()).unwrap_or_default();
        let total_memory = sys.total_memory();
        let used_memory = sys.used_memory();

        let disks = Disks::new_with_refreshed_list();
        let mut total_disk = 0u64;
        let mut used_disk = 0u64;
        for disk in &disks {
            total_disk += disk.total_space();
            used_disk += disk.total_space() - disk.available_space();
        }

        let uptime = System::uptime();

        crate::models::SystemInfo {
            hostname,
            os,
            os_version,
            cpu_count,
            cpu_brand,
            total_memory,
            used_memory,
            total_disk,
            used_disk,
            uptime,
        }
    }

    pub async fn get_metrics(&self) -> Vec<SystemMetrics> {
        self.metrics.read().await.clone()
    }

    pub async fn get_latest_metric(&self) -> Option<SystemMetrics> {
        self.metrics.read().await.last().cloned()
    }
}
