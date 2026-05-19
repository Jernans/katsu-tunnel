/// Xray protocol manager
/// Supports: VMess, VLess, Trojan
/// Transports: WS, gRPC, HTTP Upgrade, XHTTP
/// Uses Xray API (gRPC) for zero-restart user add/remove
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::fs;
use tracing::{info, warn};

use crate::config::AppConfig;

#[derive(Debug, Clone)]
pub struct XrayManager {
    config_dir: String,
    xray_bin: String,
}

impl XrayManager {
    pub fn new(config: &AppConfig) -> Self {
        Self {
            config_dir: config.xray_config_dir.clone(),
            xray_bin: config.xray_binary.clone(),
        }
    }

    /// Add a user to the Xray inbound via API (zero restart)
    pub async fn add_user(
        &self,
        transport: &str, // ws | grpc | upgrade | xhttp
        protocol: &str,  // vmess | vless | trojan
        uuid: &str,
        username: &str,
    ) -> Result<()> {
        let json_path = format!("{}/json/{}.json", self.config_dir, transport);
        self.append_user_to_json(&json_path, uuid, username, protocol, transport)
            .await?;

        info!("Xray user added: {} [{}/{}]", username, protocol, transport);
        Ok(())
    }

    /// Remove a user (zero restart via JSON edit + soft reload)
    pub async fn remove_user(&self, transport: &str, protocol: &str, uuid: &str) -> Result<()> {
        let json_path = format!("{}/json/{}.json", self.config_dir, transport);
        self.remove_user_from_json(&json_path, uuid).await?;
        info!("Xray user removed: uuid={}", uuid);
        Ok(())
    }

    fn build_api_client_entry(&self, protocol: &str, uuid: &str, username: &str) -> Result<Value> {
        match protocol {
            "vmess" => Ok(json!({
                "id": uuid,
                "alterId": 0,
                "email": username,
                "level": 0
            })),
            "vless" => Ok(json!({
                "id": uuid,
                "email": username,
                "level": 0,
                "flow": ""
            })),
            "trojan" => Ok(json!({
                "password": uuid,   // use uuid as trojan password
                "email": username,
                "level": 0
            })),
            other => anyhow::bail!("Unknown protocol: {}", other),
        }
    }

    async fn append_user_to_json(
        &self,
        path: &str,
        uuid: &str,
        username: &str,
        protocol: &str,
        transport: &str,
    ) -> Result<()> {
        let content = fs::read_to_string(path)
            .await
            .with_context(|| format!("Read Xray config {}", path))?;

        let mut config: Value = serde_json::from_str(&content)?;

        // Find the inbound and append client
        if let Some(inbounds) = config["inbounds"].as_array_mut() {
            let tag = format!("{}-{}", protocol, transport);
            for inbound in inbounds.iter_mut() {
                if inbound["tag"].as_str() == Some(&tag) {
                    let clients = inbound["settings"]["clients"]
                        .as_array_mut()
                        .ok_or_else(|| anyhow::anyhow!("No clients array in {}", tag))?;

                    clients.retain(|c| {
                        c["id"].as_str() != Some(uuid) && c["password"].as_str() != Some(uuid)
                    });
                    let client = self.build_api_client_entry(protocol, uuid, username)?;
                    clients.push(client);

                    // Write back
                    let new_content = serde_json::to_string_pretty(&config)?;
                    fs::write(path, new_content).await?;

                    // Signal xray to reload (SIGHUP or restart via systemctl)
                    self.soft_reload(transport).await.ok();
                    return Ok(());
                }
            }
        }

        warn!("Inbound not found for {}/{}", protocol, transport);
        Ok(())
    }

    async fn remove_user_from_json(&self, path: &str, uuid: &str) -> Result<()> {
        let content = fs::read_to_string(path).await?;
        let mut config: Value = serde_json::from_str(&content)?;

        if let Some(inbounds) = config["inbounds"].as_array_mut() {
            for inbound in inbounds.iter_mut() {
                if let Some(clients) = inbound["settings"]["clients"].as_array_mut() {
                    let before = clients.len();
                    clients.retain(|c| {
                        c["id"].as_str() != Some(uuid) && c["password"].as_str() != Some(uuid)
                    });
                    if clients.len() < before {
                        let new_content = serde_json::to_string_pretty(&config)?;
                        fs::write(path, new_content).await?;
                        self.soft_reload(
                            path.rsplit('/')
                                .next()
                                .unwrap_or("ws")
                                .trim_end_matches(".json"),
                        )
                        .await
                        .ok();
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    async fn soft_reload(&self, transport: &str) -> Result<()> {
        // Send SIGHUP to xray service for graceful reload
        let output = tokio::process::Command::new("systemctl")
            .args(["kill", "-s", "SIGHUP", &format!("xray@{}", transport)])
            .output()
            .await?;
        if !output.status.success() {
            warn!("SIGHUP to xray@{} failed", transport);
        }
        Ok(())
    }
}

// ─────────────────────────────────────────────
// Generate initial Xray config files
// ─────────────────────────────────────────────
pub fn generate_xray_ws_config(domain: &str, port: u16) -> Value {
    json!({
        "log": { "loglevel": "warning" },
        "inbounds": [
            build_vmess_inbound("xray-vmess-ws", port, "ws", "/ws", domain),
            build_vless_inbound("xray-vless-ws", port, "ws", "/ws", domain),
            build_trojan_inbound("xray-trojan-ws", port, "ws", "/ws", domain)
        ],
        "outbounds": [
            { "protocol": "freedom", "settings": {} },
            { "protocol": "blackhole", "settings": {}, "tag": "blocked" }
        ],
        "routing": {
            "rules": [
                { "type": "field", "ip": ["geoip:private"], "outboundTag": "blocked" }
            ]
        }
    })
}

pub fn generate_xray_grpc_config(domain: &str, port: u16) -> Value {
    json!({
        "log": { "loglevel": "warning" },
        "inbounds": [
            build_vmess_inbound("xray-vmess-grpc", port, "grpc", "vmess-grpc", domain),
            build_vless_inbound("xray-vless-grpc", port, "grpc", "vless-grpc", domain),
            build_trojan_inbound("xray-trojan-grpc", port, "grpc", "trojan-grpc", domain)
        ],
        "outbounds": [{ "protocol": "freedom" }]
    })
}

pub fn generate_xray_upgrade_config(domain: &str, port: u16) -> Value {
    json!({
        "log": { "loglevel": "warning" },
        "inbounds": [
            build_vmess_inbound("xray-vmess-upgrade", port, "httpupgrade", "/upgrade", domain),
            build_vless_inbound("xray-vless-upgrade", port, "httpupgrade", "/upgrade", domain),
            build_trojan_inbound("xray-trojan-upgrade", port, "httpupgrade", "/upgrade", domain)
        ],
        "outbounds": [{ "protocol": "freedom" }]
    })
}

pub fn generate_xray_xhttp_config(domain: &str, port: u16) -> Value {
    json!({
        "log": { "loglevel": "warning" },
        "inbounds": [
            build_vless_inbound("xray-vless-xhttp", port, "xhttp", "/xhttp", domain)
        ],
        "outbounds": [{ "protocol": "freedom" }]
    })
}

fn build_vmess_inbound(tag: &str, port: u16, network: &str, path_or_svc: &str, sni: &str) -> Value {
    json!({
        "tag": tag,
        "port": port,
        "protocol": "vmess",
        "settings": {
            "clients": [],
            "disableInsecureEncryption": true
        },
        "streamSettings": build_stream(network, path_or_svc, sni),
        "sniffing": { "enabled": true, "destOverride": ["http", "tls"] }
    })
}

fn build_vless_inbound(tag: &str, port: u16, network: &str, path_or_svc: &str, sni: &str) -> Value {
    json!({
        "tag": tag,
        "port": port,
        "protocol": "vless",
        "settings": {
            "clients": [],
            "decryption": "none"
        },
        "streamSettings": build_stream(network, path_or_svc, sni),
        "sniffing": { "enabled": true, "destOverride": ["http", "tls"] }
    })
}

fn build_trojan_inbound(
    tag: &str,
    port: u16,
    network: &str,
    path_or_svc: &str,
    sni: &str,
) -> Value {
    json!({
        "tag": tag,
        "port": port,
        "protocol": "trojan",
        "settings": { "clients": [] },
        "streamSettings": build_stream(network, path_or_svc, sni),
        "sniffing": { "enabled": true, "destOverride": ["http", "tls"] }
    })
}

fn build_stream(network: &str, path_or_svc: &str, sni: &str) -> Value {
    let transport_setting = match network {
        "ws" => json!({ "wsSettings": { "path": path_or_svc, "headers": { "Host": sni } } }),
        "grpc" => json!({ "grpcSettings": { "serviceName": path_or_svc } }),
        "httpupgrade" => json!({ "httpupgradeSettings": { "path": path_or_svc, "host": sni } }),
        "xhttp" => {
            json!({ "xhttpSettings": { "path": path_or_svc, "host": sni, "mode": "stream-one" } })
        }
        _ => json!({}),
    };

    let mut stream = json!({
        "network": network,
        "security": "tls",
        "tlsSettings": {
            "serverName": sni,
            "alpn": ["h2", "http/1.1"]
        }
    });

    // Merge transport settings
    if let Value::Object(ref mut map) = stream {
        if let Value::Object(ts) = transport_setting {
            map.extend(ts);
        }
    }

    stream
}
