use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppConfig {
    // Server
    pub listen_addr: String,
    pub listen_port: u16,
    pub domain: String,
    pub server_name: String,

    // Database
    pub database_url: String,

    // Security
    pub jwt_secret: String,
    pub api_master_token: String,

    // Telegram
    pub telegram_token: String,
    pub telegram_chat_id: String,

    // Protocols - ports
    pub ssh_port: u16,
    pub dropbear_port: u16,
    pub ssh_ws_port: u16,
    pub ovpn_port: u16,
    pub xray_ws_port: u16,
    pub xray_grpc_port: u16,
    pub xray_upgrade_port: u16,
    pub xray_xhttp_port: u16,
    pub ss_port: u16,
    pub ss_method: String,
    pub noobzvpn_port: u16,
    pub udpzivpn_port: u16,
    pub slowdns_port: u16,
    pub squid_port: u16,

    // Xray paths
    pub xray_config_dir: String,
    pub xray_binary: String,

    // Behaviour
    pub quota_lock_action: String,       // lock | disconnect
    pub expire_check_interval_secs: u64,
    pub session_cleanup_secs: u64,
    pub bw_flush_interval_secs: u64,

    // Webhook
    pub webhook_retry_attempts: u32,
    pub webhook_retry_delay_secs: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            listen_addr: "0.0.0.0".into(),
            listen_port: 8080,
            domain: "vpn.example.com".into(),
            server_name: "KatsuTunnel v1.0".into(),
            database_url: "sqlite:///var/lib/katsu-tunnel/db.sqlite3?mode=rwc".into(),
            jwt_secret: "CHANGE_ME_STRONG_SECRET_HERE".into(),
            api_master_token: "".into(),
            telegram_token: "".into(),
            telegram_chat_id: "".into(),
            ssh_port: 22,
            dropbear_port: 109,
            ssh_ws_port: 2082,
            ovpn_port: 1194,
            xray_ws_port: 443,
            xray_grpc_port: 443,
            xray_upgrade_port: 443,
            xray_xhttp_port: 443,
            ss_port: 8388,
            ss_method: "aes-256-gcm".into(),
            noobzvpn_port: 8080,
            udpzivpn_port: 7300,
            slowdns_port: 53,
            squid_port: 3128,
            xray_config_dir: "/etc/xray".into(),
            xray_binary: "/usr/local/bin/xray".into(),
            quota_lock_action: "lock".into(),
            expire_check_interval_secs: 60,
            session_cleanup_secs: 120,
            bw_flush_interval_secs: 10,
            webhook_retry_attempts: 3,
            webhook_retry_delay_secs: 5,
        }
    }
}

impl AppConfig {
    pub fn load(path: &str) -> Result<Self> {
        if !std::path::Path::new(path).exists() {
            tracing::warn!("Config file not found at {path}, using defaults");
            return Ok(Self::default());
        }
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config: {path}"))?;
        toml::from_str(&content)
            .with_context(|| format!("Failed to parse config: {path}"))
    }

    pub fn example_toml() -> String {
        let d = Self::default();
        toml::to_string_pretty(&d).unwrap()
    }
}
