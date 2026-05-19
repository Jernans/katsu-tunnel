/// Shadowsocks management helper
/// Shadowsocks-rust is used as the backend process.
/// This module handles config generation and multi-user password management.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use tokio::fs;
use tracing::info;

use crate::config::AppConfig;

#[derive(Debug, Serialize, Deserialize)]
struct SsConfig {
    server: String,
    server_port: u16,
    method: String,
    password: Option<String>,
    users: Option<Vec<SsUser>>,
    mode: String,
    fast_open: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct SsUser {
    name: String,
    password: String,
}

pub async fn generate_config(
    config: &AppConfig,
    passwords: Vec<(String, String)>,
) -> Result<String> {
    let users: Vec<SsUser> = passwords
        .into_iter()
        .map(|(name, password)| SsUser { name, password })
        .collect();

    let ss_config = json!({
        "server": "0.0.0.0",
        "server_port": config.ss_port,
        "method": config.ss_method,
        "mode": "tcp_and_udp",
        "fast_open": true,
        "users": users
    });

    Ok(serde_json::to_string_pretty(&ss_config)?)
}

pub async fn write_config(config: &AppConfig, content: &str) -> Result<()> {
    let path = format!("{}/shadowsocks.json", config.xray_config_dir);
    fs::write(&path, content).await?;
    info!("Shadowsocks config written to {}", path);
    Ok(())
}

pub async fn reload() -> Result<()> {
    tokio::process::Command::new("systemctl")
        .args(["restart", "shadowsocks-rust"])
        .status()
        .await?;
    Ok(())
}
