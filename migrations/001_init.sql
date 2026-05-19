-- KatsuTunnel Database Schema v1.0
-- SQLite

PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;

-- ============================================================
-- USERS / ACCOUNTS
-- ============================================================
CREATE TABLE IF NOT EXISTS accounts (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid        TEXT NOT NULL UNIQUE,           -- UUID v4 for Xray
    username    TEXT NOT NULL UNIQUE,
    password    TEXT NOT NULL,                  -- bcrypt
    protocol    TEXT NOT NULL,                  -- ssh, vmess, vless, trojan, ss, noobz, udpzivpn
    transport   TEXT,                           -- ws, grpc, upgrade, xhttp, tcp
    status      TEXT NOT NULL DEFAULT 'active', -- active, expired, locked, suspended
    quota_bytes INTEGER NOT NULL DEFAULT 0,     -- 0 = unlimited
    used_bytes  INTEGER NOT NULL DEFAULT 0,
    max_ip      INTEGER NOT NULL DEFAULT 2,     -- max concurrent IPs
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    expired_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (datetime('now')),
    note        TEXT
);

CREATE INDEX IF NOT EXISTS idx_accounts_username ON accounts(username);
CREATE INDEX IF NOT EXISTS idx_accounts_uuid ON accounts(uuid);
CREATE INDEX IF NOT EXISTS idx_accounts_status ON accounts(status);
CREATE INDEX IF NOT EXISTS idx_accounts_expired_at ON accounts(expired_at);

-- ============================================================
-- ACTIVE SESSIONS (realtime connections)
-- ============================================================
CREATE TABLE IF NOT EXISTS sessions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    session_id  TEXT NOT NULL UNIQUE,           -- internal session handle
    protocol    TEXT NOT NULL,
    transport   TEXT,
    ip_address  TEXT NOT NULL,
    device_id   TEXT,                           -- user-agent or device fingerprint
    connected_at TEXT NOT NULL DEFAULT (datetime('now')),
    last_seen   TEXT NOT NULL DEFAULT (datetime('now')),
    rx_bytes    INTEGER NOT NULL DEFAULT 0,
    tx_bytes    INTEGER NOT NULL DEFAULT 0,
    is_active   INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_sessions_account_id ON sessions(account_id);
CREATE INDEX IF NOT EXISTS idx_sessions_ip ON sessions(ip_address);
CREATE INDEX IF NOT EXISTS idx_sessions_active ON sessions(is_active);

-- ============================================================
-- BANDWIDTH LOG (daily rollup)
-- ============================================================
CREATE TABLE IF NOT EXISTS bandwidth_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    log_date    TEXT NOT NULL,                  -- YYYY-MM-DD
    rx_bytes    INTEGER NOT NULL DEFAULT 0,
    tx_bytes    INTEGER NOT NULL DEFAULT 0,
    UNIQUE(account_id, log_date)
);

CREATE INDEX IF NOT EXISTS idx_bwlog_account ON bandwidth_log(account_id, log_date);

-- ============================================================
-- SERVER CONFIG
-- ============================================================
CREATE TABLE IF NOT EXISTS server_config (
    key         TEXT PRIMARY KEY,
    value       TEXT NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

-- ============================================================
-- API TOKENS  (for REST API auth)
-- ============================================================
CREATE TABLE IF NOT EXISTS api_tokens (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    token_hash  TEXT NOT NULL UNIQUE,           -- sha256
    role        TEXT NOT NULL DEFAULT 'admin',  -- admin, readonly, billing
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    last_used   TEXT,
    is_active   INTEGER NOT NULL DEFAULT 1
);

-- ============================================================
-- WEBHOOK ENDPOINTS
-- ============================================================
CREATE TABLE IF NOT EXISTS webhooks (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    url         TEXT NOT NULL,
    secret      TEXT NOT NULL,
    events      TEXT NOT NULL,                  -- JSON array: ["account.created","account.expired",...]
    is_active   INTEGER NOT NULL DEFAULT 1,
    created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

-- ============================================================
-- WEBHOOK DELIVERY LOG
-- ============================================================
CREATE TABLE IF NOT EXISTS webhook_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    webhook_id  INTEGER NOT NULL REFERENCES webhooks(id) ON DELETE CASCADE,
    event       TEXT NOT NULL,
    payload     TEXT NOT NULL,
    status_code INTEGER,
    delivered   INTEGER NOT NULL DEFAULT 0,
    attempts    INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    delivered_at TEXT
);

-- ============================================================
-- AUDIT LOG
-- ============================================================
CREATE TABLE IF NOT EXISTS audit_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    action      TEXT NOT NULL,                  -- create, delete, extend, lock, kick, ...
    target      TEXT NOT NULL,                  -- username or entity
    performed_by TEXT NOT NULL,                 -- admin token name or 'system'
    detail      TEXT,                           -- JSON
    ip_address  TEXT,
    created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

-- ============================================================
-- DEFAULT SEED DATA
-- ============================================================
INSERT OR IGNORE INTO server_config(key, value) VALUES
    ('domain', 'vpn.example.com'),
    ('server_name', 'KatsuTunnel v1.0'),
    ('telegram_token', ''),
    ('telegram_chat_id', ''),
    ('xray_ws_port', '443'),
    ('xray_grpc_port', '443'),
    ('xray_upgrade_port', '443'),
    ('xray_xhttp_port', '443'),
    ('ssh_port', '22'),
    ('dropbear_port', '109'),
    ('slowdns_port', '53'),
    ('noobzvpn_port', '8080'),
    ('udpzivpn_port', '7300'),
    ('ss_port', '8388'),
    ('ss_method', 'aes-256-gcm'),
    ('quota_lock_action', 'lock'),  -- lock | disconnect
    ('auto_expire_check_interval', '60'); -- seconds
