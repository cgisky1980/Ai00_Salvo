use std::env;

use anyhow::Result;

pub fn get_env(name: &str) -> String {
    env::var(name).unwrap_or_default()
}

pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

pub fn print_message(msg: &str) {
    tracing::info!("[script] {}", msg);
}