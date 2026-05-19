# KatsuTunnel — Deployment Guide
> Production VPS Tunnel Management System

---

## Requirements

| Item | Spec |
|---|---|
| OS | Ubuntu 22.04 LTS **or** Debian 11 |
| RAM | Minimum 512MB (1GB recommended) |
| CPU | 1 vCPU minimum |
| Storage | 5GB minimum |
| VPS type | KVM (OpenVZ not supported) |
| Domain | Pointing to your VPS IP (A record) |

---

## Quick Install

```bash
# One command install:
curl -fsSL https://raw.githubusercontent.com/your-org/katsu-tunnel/main/scripts/install.sh | bash -s -- yourdomain.com
```

Or manually:
```bash
git clone https://github.com/your-org/katsu-tunnel.git
cd katsu-tunnel
chmod +x scripts/install.sh
bash scripts/install.sh yourdomain.com
```

---

## Build from Source

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env

# Clone & build
git clone https://github.com/your-org/katsu-tunnel.git /opt/katsu-tunnel
cd /opt/katsu-tunnel
cargo build --release

# Install binary
install -m 755 target/release/katsu-tunnel /usr/local/bin/katsu-tunnel
```

---

## Post-Install Setup

### 1. Add your Telegram bot (optional)

Edit `/etc/katsu-tunnel/config.toml`:
```toml
telegram_token = "123456789:AAABBBCCC..."
telegram_chat_id = "987654321"
```

Restart: `systemctl restart katsu-tunnel`

### 2. Add First API Token to Database

```bash
# Generate a token
katsu-tunnel gen-token --name admin --role admin

# Example output:
# Token: abc123...
# SHA256Hash: def456...
# 
# Insert into DB:
sqlite3 /var/lib/katsu-tunnel/db.sqlite3 \
  "INSERT INTO api_tokens(name,token_hash,role) VALUES('admin','<SHA256Hash>','admin');"
```

### 3. Access Dashboard

Navigate to: `https://yourdomain.com/dashboard`

Enter your raw API token to login.

---

## REST API Reference

Base URL: `https://yourdomain.com/api/v1`

### Authentication

```bash
# Get JWT from raw token
curl -X POST /api/v1/auth/token \
  -H "Content-Type: application/json" \
  -d '{"token": "your_raw_token"}'

# Or use X-Api-Token header directly
curl /api/v1/stats -H "X-Api-Token: your_raw_token"
```

### Accounts

```bash
# List accounts
GET /api/v1/accounts?page=1&limit=20&status=active&search=user

# Create account
POST /api/v1/accounts
{
  "username": "user1",
  "password": "pass123",
  "protocol": "vmess",      # ssh | vmess | vless | trojan | ss | noobz | udpzivpn
  "transport": "ws",        # ws | grpc | upgrade | xhttp
  "days": 30,
  "quota_gb": 10,           # 0 = unlimited
  "max_ip": 2
}

# Get account
GET /api/v1/accounts/:id

# Update account
PUT /api/v1/accounts/:id
{ "status": "active", "quota_gb": 20, "max_ip": 3 }

# Delete account
DELETE /api/v1/accounts/:id

# Extend expiry
POST /api/v1/accounts/:id/extend
{ "days": 30 }

# Reset quota
POST /api/v1/accounts/:id/reset-quota

# Lock / Unlock
POST /api/v1/accounts/:id/lock
POST /api/v1/accounts/:id/unlock

# Force disconnect
POST /api/v1/accounts/:id/kick
```

### Stats

```bash
GET /api/v1/stats                   # Server stats
GET /api/v1/stats/sessions          # All live sessions
GET /api/v1/stats/bandwidth/:id     # 30-day bandwidth history
GET /api/v1/accounts/:id/sessions   # Sessions for account
```

### Webhooks

```bash
# Register webhook
POST /api/v1/webhooks
{
  "url": "https://billing.example.com/webhook",
  "secret": "mysecret",
  "events": ["account.created", "account.expired", "account.quota_exceeded"]
}

# Available events:
# account.created, account.updated, account.deleted
# account.expired, account.extended
# account.quota_exceeded
# * (all events)
```

### Billing Callback

```bash
# External billing system calls this to manage accounts
POST /api/v1/callback/billing
{
  "action": "create",       # create | extend | delete | reset_quota
  "username": "user1",
  "password": "pass123",
  "protocol": "ssh",
  "days": 30,
  "quota_gb": 5
}
```

---

## Telegram Bot Commands

| Command | Description |
|---|---|
| `/status` | Server stats |
| `/listuser` | List active users |
| `/adduser <user> <pass> <proto> <days> [quota]` | Create account |
| `/deluser <username>` | Delete account |
| `/extend <username> <days>` | Extend expiry |
| `/kick <username>` | Force disconnect |
| `/lock <username>` | Lock account |
| `/unlock <username>` | Unlock account |
| `/info <username>` | Account details |

---

## Protocol Ports

| Protocol | Port | Notes |
|---|---|---|
| OpenSSH | 22 | Standard SSH |
| Dropbear | 109 | Alternative SSH |
| SSH WebSocket | 443/ws | Via Nginx |
| VMess WS | 443/vmess-ws | Via Nginx |
| VLess WS | 443/vless-ws | Via Nginx |
| Trojan WS | 443/trojan-ws | Via Nginx |
| VMess gRPC | 443/vmess-grpc | Via Nginx |
| VLess gRPC | 443/vless-grpc | Via Nginx |
| Trojan gRPC | 443/trojan-grpc | Via Nginx |
| VLess Upgrade | 443/upgrade | Via Nginx |
| VLess XHTTP | 443/xhttp | Via Nginx |
| Shadowsocks | 8388 | TCP+UDP |
| NoobzVPN | 8081 | TCP |
| UDP-ZIVPN | 7300 | badVPN relay |
| SlowDNS | 53 | DNS tunneling |
| Squid | 3128 | HTTP proxy |
| API/Dashboard | 8080 | Internal only |

---

## Service Management

```bash
# Status
systemctl status katsu-tunnel
systemctl status xray@ws xray@grpc xray@upgrade xray@xhttp

# Restart
systemctl restart katsu-tunnel

# Logs
journalctl -u katsu-tunnel -f
journalctl -u xray@ws -f

# Database
sqlite3 /var/lib/katsu-tunnel/db.sqlite3 ".tables"
```

---

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│                      Internet                           │
└──────────────────────────┬──────────────────────────────┘
                           │ :443 / :80
┌──────────────────────────▼──────────────────────────────┐
│                       Nginx                             │
│    TLS termination + reverse proxy                      │
└────┬─────────┬──────────┬──────────┬───────────┬────────┘
     │         │          │          │           │
  /ws      /vmess-ws  /vless-ws  /grpc/*     /xhttp
     │         │          │          │           │
┌────▼─────────▼──────────▼──────────▼───────────▼────────┐
│               KatsuTunnel (Rust/Tokio)                  │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────────┐  │
│  │ REST API │ │SSH-WS    │ │ Manager  │ │ Telegram  │  │
│  │   Auth   │ │ Relay    │ │ (expire/ │ │    Bot    │  │
│  │  Webhk   │ │          │ │  quota)  │ │           │  │
│  └──────────┘ └──────────┘ └──────────┘ └───────────┘  │
│  ┌──────────────────────────────────────────────────┐   │
│  │         Session Tracker (DashMap)                │   │
│  │   realtime IP/device/bandwidth per session       │   │
│  └──────────────────────────────────────────────────┘   │
│  ┌──────────────────────────────────────────────────┐   │
│  │         SQLite Database                          │   │
│  │  accounts | sessions | bandwidth_log | webhooks  │   │
│  └──────────────────────────────────────────────────┘   │
└────────────────────────┬────────────────────────────────┘
                         │
         ┌───────────────┼───────────────┐
         │               │               │
    xray@ws          xray@grpc      xray@upgrade
    (VMess/VLess     (gRPC)         (HTTP Upgrade)
    /Trojan WS)
```

---

## Config Reference (`/etc/katsu-tunnel/config.toml`)

```toml
listen_addr = "127.0.0.1"    # Bind address for API
listen_port = 8080

domain = "vpn.example.com"
server_name = "KatsuTunnel v1.0"

database_url = "sqlite:///var/lib/katsu-tunnel/db.sqlite3?mode=rwc"

jwt_secret = "<strong random string>"
api_master_token = ""          # Optional direct token

telegram_token = ""            # BotFather token
telegram_chat_id = ""          # Your Telegram user ID

quota_lock_action = "lock"     # "lock" or "disconnect"
expire_check_interval_secs = 60
session_cleanup_secs = 120
bw_flush_interval_secs = 10
```

---

*KatsuTunnel v1.0 — Built with ❤️ by KatsuAI ⚡*
