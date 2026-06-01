use std::fs;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use crate::logger::rate_limiter::{RateLimitedMakeWriter, SharedRateLimiter};
use crate::config::LogConfig;

const MAX_LOG_SIZE_BYTES: u64 = 1024 * 1024 * 1024; // 1GB

pub fn init_logger(config: &LogConfig) -> anyhow::Result<()> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&config.level));

    let max_size = config
        .max_log_size_gb
        .map(|gb| (gb as u64) * 1024 * 1024 * 1024)
        .unwrap_or(MAX_LOG_SIZE_BYTES);
    let retention = config.file_retention_days;

    if config.file_enabled {
        fs::create_dir_all(&config.file_dir)?;
        clean_old_logs(&config.file_dir, retention, max_size);
    }

    if config.access_log_enabled && !config.access_log_dir.is_empty() {
        fs::create_dir_all(&config.access_log_dir)?;
        clean_old_logs(&config.access_log_dir, retention, max_size);
    }

    if config.vhost_access_logs {
        let vhost_logs_dir = std::path::Path::new("logs").join("vhosts");
        let _ = fs::create_dir_all(&vhost_logs_dir);
        clean_old_logs(
            vhost_logs_dir.to_str().unwrap_or("logs/vhosts"),
            retention,
            max_size,
        );
    }

    let cleanup_dirs: Vec<String> = {
        let mut dirs = Vec::new();
        if config.file_enabled {
            dirs.push(config.file_dir.clone());
        }
        if config.access_log_enabled && !config.access_log_dir.is_empty() {
            dirs.push(config.access_log_dir.clone());
        }
        if config.vhost_access_logs {
            dirs.push("logs/vhosts".to_string());
        }
        dirs
    };
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            for dir in &cleanup_dirs {
                clean_old_logs(dir, retention, max_size);
            }
        }
    });

    let log_rate_limiter = Arc::new(SharedRateLimiter::new(
        Some(5),     // 5 MB/sec
        Some(512),   // 512 MB per file
        Some(8192),  // 8 KB per line
    ));

    if config.console && config.file_enabled {
        let rotation = match config.file_rotation.as_str() {
            "hourly" => Rotation::HOURLY,
            "minutely" => Rotation::MINUTELY,
            _ => Rotation::DAILY,
        };
        let file_appender = RollingFileAppender::new(rotation, &config.file_dir, "ai00-salvo.log");
        let limited_writer =
            RateLimitedMakeWriter::new(file_appender, log_rate_limiter.clone());

        if config.console_color {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer())
                .with(
                    tracing_subscriber::fmt::layer()
                        .with_writer(limited_writer)
                        .with_ansi(false),
                )
                .init();
        } else {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer().with_ansi(false))
                .with(
                    tracing_subscriber::fmt::layer()
                        .with_writer(limited_writer)
                        .with_ansi(false),
                )
                .init();
        }
    } else if config.console {
        if config.console_color {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer())
                .init();
        } else {
            tracing_subscriber::registry()
                .with(filter)
                .with(tracing_subscriber::fmt::layer().with_ansi(false))
                .init();
        }
    } else if config.file_enabled {
        let rotation = match config.file_rotation.as_str() {
            "hourly" => Rotation::HOURLY,
            "minutely" => Rotation::MINUTELY,
            _ => Rotation::DAILY,
        };
        let file_appender = RollingFileAppender::new(rotation, &config.file_dir, "ai00-salvo.log");
        let limited_writer =
            RateLimitedMakeWriter::new(file_appender, log_rate_limiter.clone());
        tracing_subscriber::registry()
            .with(filter)
            .with(
                tracing_subscriber::fmt::layer()
                    .with_writer(limited_writer)
                    .with_ansi(false),
            )
            .init();
    } else {
        tracing_subscriber::registry().with(filter).init();
    }

    Ok(())
}

fn clean_old_logs(dir: &str, retention_days: u32, max_size_bytes: u64) {
    let retention_secs = if retention_days == 0 {
        7 * 86400
    } else {
        retention_days as u64 * 86400
    };

    let now = SystemTime::now();
    let dir_path = std::path::Path::new(dir);

    let mut files: Vec<(std::path::PathBuf, SystemTime, u64)> = Vec::new();

    if let Ok(entries) = fs::read_dir(dir_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = match path.file_name().and_then(|n| n.to_str()) {
                Some(n) => n,
                None => continue,
            };
            if !name.starts_with("ai00-salvo.log")
                && !name.starts_with("access")
                && !name.starts_with("ai00-salvo")
            {
                continue;
            }
            if let Ok(metadata) = entry.metadata() {
                let mtime = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                let size = metadata.len();
                files.push((path, mtime, size));
            }
        }
    }

    files.sort_by_key(|(_, mtime, _)| *mtime);

    let mut total_size: u64 = files.iter().map(|(_, _, s)| s).sum();

    for (path, mtime, size) in files.iter() {
        let should_delete = match now.duration_since(*mtime) {
            Ok(elapsed) => elapsed.as_secs() > retention_secs,
            Err(_) => true,
        };

        if should_delete {
            let _ = fs::remove_file(path);
            total_size = total_size.saturating_sub(*size);
        }
    }

    if total_size > max_size_bytes {
        let mut remaining: Vec<_> = Vec::new();
        if let Ok(entries) = fs::read_dir(dir_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = match path.file_name().and_then(|n| n.to_str()) {
                    Some(n) => n,
                    None => continue,
                };
                if !name.starts_with("ai00-salvo.log")
                    && !name.starts_with("access")
                    && !name.starts_with("ai00-salvo")
                {
                    continue;
                }
                if let Ok(metadata) = entry.metadata() {
                    let mtime = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                    let size = metadata.len();
                    remaining.push((path, mtime, size));
                }
            }
        }
        remaining.sort_by_key(|(_, mtime, _)| *mtime);

        let mut current_total: u64 = remaining.iter().map(|(_, _, s)| s).sum();
        for (path, _, size) in remaining.iter() {
            if current_total <= max_size_bytes {
                break;
            }
            let _ = fs::remove_file(path);
            current_total = current_total.saturating_sub(*size);
        }
    }
}