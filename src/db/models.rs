use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

// ─────────────────────────────────────────────
// Account / User
// ─────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Account {
    pub id: i64,
    pub uuid: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password: String,
    pub protocol: String,
    pub transport: Option<String>,
    pub status: String,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub max_ip: i64,
    pub created_at: String,
    pub expired_at: String,
    pub updated_at: String,
    pub note: Option<String>,
}

impl Account {
    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    pub fn is_quota_exceeded(&self) -> bool {
        self.quota_bytes > 0 && self.used_bytes >= self.quota_bytes
    }

    pub fn quota_remaining(&self) -> i64 {
        if self.quota_bytes == 0 {
            i64::MAX
        } else {
            (self.quota_bytes - self.used_bytes).max(0)
        }
    }
}

// ─────────────────────────────────────────────
// Session (realtime connection)
// ─────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Session {
    pub id: i64,
    pub account_id: i64,
    pub session_id: String,
    pub protocol: String,
    pub transport: Option<String>,
    pub ip_address: String,
    pub device_id: Option<String>,
    pub connected_at: String,
    pub last_seen: String,
    pub rx_bytes: i64,
    pub tx_bytes: i64,
    pub is_active: i64,
}

// ─────────────────────────────────────────────
// Bandwidth log
// ─────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct BandwidthLog {
    pub id: i64,
    pub account_id: i64,
    pub log_date: String,
    pub rx_bytes: i64,
    pub tx_bytes: i64,
}

// ─────────────────────────────────────────────
// API Token
// ─────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ApiToken {
    pub id: i64,
    pub name: String,
    pub token_hash: String,
    pub role: String,
    pub created_at: String,
    pub last_used: Option<String>,
    pub is_active: i64,
}

// ─────────────────────────────────────────────
// Webhook
// ─────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Webhook {
    pub id: i64,
    pub url: String,
    pub secret: String,
    pub events: String,
    pub is_active: i64,
    pub created_at: String,
}

// ─────────────────────────────────────────────
// Request / Response DTOs
// ─────────────────────────────────────────────
#[derive(Debug, Deserialize)]
pub struct CreateAccountRequest {
    pub username: String,
    pub password: String,
    pub protocol: String,
    pub transport: Option<String>,
    pub quota_gb: Option<f64>,    // GB, 0 = unlimited
    pub max_ip: Option<i64>,
    pub days: i64,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAccountRequest {
    pub password: Option<String>,
    pub status: Option<String>,
    pub quota_gb: Option<f64>,
    pub max_ip: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ExtendAccountRequest {
    pub days: i64,
}

#[derive(Debug, Deserialize)]
pub struct PaginationQuery {
    pub page: Option<u32>,
    pub limit: Option<u32>,
    pub protocol: Option<String>,
    pub status: Option<String>,
    pub search: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AccountResponse {
    pub id: i64,
    pub uuid: String,
    pub username: String,
    pub protocol: String,
    pub transport: Option<String>,
    pub status: String,
    pub quota_bytes: i64,
    pub used_bytes: i64,
    pub quota_remaining: i64,
    pub max_ip: i64,
    pub active_sessions: i64,
    pub created_at: String,
    pub expired_at: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ServerStats {
    pub total_accounts: i64,
    pub active_accounts: i64,
    pub expired_accounts: i64,
    pub locked_accounts: i64,
    pub active_sessions: i64,
    pub total_rx_today: i64,
    pub total_tx_today: i64,
}
