/// Telegram Bot for KatsuTunnel
/// Commands: /start /status /adduser /deluser /listuser /extend /kick /help
use std::sync::Arc;
use tracing::{error, info, warn};

use crate::api::AppState;
use crate::db::{models::*, queries};
use crate::utils::format::format_bytes;

const POLL_INTERVAL_SECS: u64 = 2;

pub async fn run_bot(state: Arc<AppState>) {
    let token = state.config.telegram_token.clone();
    let admin_chat = state.config.telegram_chat_id.clone();

    if token.is_empty() {
        return;
    }

    info!("Telegram bot started");

    let mut offset: i64 = 0;

    loop {
        match get_updates(&state.http_client, &token, offset).await {
            Ok(updates) => {
                for update in updates {
                    offset = update.update_id + 1;

                    if let Some(msg) = update.message {
                        // Only respond to admin
                        let chat_id = msg.chat.id.to_string();
                        if !admin_chat.is_empty() && chat_id != admin_chat {
                            continue;
                        }

                        if let Some(text) = msg.text {
                            let response = handle_command(&text, &state).await;
                            send_message(&state.http_client, &token, &chat_id, &response)
                                .await
                                .ok();
                        }
                    }
                }
            }
            Err(e) => {
                warn!("Telegram poll error: {e}");
            }
        }

        tokio::time::sleep(tokio::time::Duration::from_secs(POLL_INTERVAL_SECS)).await;
    }
}

async fn handle_command(text: &str, state: &AppState) -> String {
    let parts: Vec<&str> = text.split_whitespace().collect();
    if parts.is_empty() {
        return "?".into();
    }

    match parts[0] {
        "/start" | "/help" => help_text(),
        "/status" => handle_status(state).await,
        "/listuser" => handle_list(state).await,

        "/adduser" => {
            // /adduser <username> <password> <protocol> <days> [quota_gb]
            if parts.len() < 5 {
                return "Usage: /adduser <user> <pass> <protocol> <days> [quota_gb]".into();
            }
            let req = CreateAccountRequest {
                username: parts[1].to_string(),
                password: parts[2].to_string(),
                protocol: parts[3].to_string(),
                transport: Some("ws".into()),
                quota_gb: parts.get(5).and_then(|v| v.parse().ok()),
                max_ip: Some(2),
                days: parts[4].parse().unwrap_or(30),
                note: None,
            };
            match queries::create_account(&state.pool, &req).await {
                Ok(acc) => format!(
                    "✅ Account Created\n👤 User: {}\n🔌 Protocol: {}\n📅 Expired: {}",
                    acc.username, acc.protocol, acc.expired_at
                ),
                Err(e) => format!("❌ Error: {e}"),
            }
        }

        "/deluser" => {
            if parts.len() < 2 {
                return "Usage: /deluser <username>".into();
            }
            match queries::get_account_by_username(&state.pool, parts[1]).await {
                Ok(acc) => {
                    state.tracker.kill_account_sessions(acc.id);
                    queries::delete_account(&state.pool, acc.id).await.ok();
                    format!("✅ User `{}` deleted", acc.username)
                }
                Err(_) => format!("❌ User `{}` not found", parts[1]),
            }
        }

        "/extend" => {
            // /extend <username> <days>
            if parts.len() < 3 {
                return "Usage: /extend <username> <days>".into();
            }
            let days: i64 = parts[2].parse().unwrap_or(0);
            if days < 1 {
                return "❌ Days must be >= 1".into();
            }
            match queries::get_account_by_username(&state.pool, parts[1]).await {
                Ok(acc) => match queries::extend_account(&state.pool, acc.id, days).await {
                    Ok(updated) => format!(
                        "✅ Extended `{}` by {}d\n📅 New expiry: {}",
                        updated.username, days, updated.expired_at
                    ),
                    Err(e) => format!("❌ {e}"),
                },
                Err(_) => format!("❌ User `{}` not found", parts[1]),
            }
        }

        "/kick" => {
            if parts.len() < 2 {
                return "Usage: /kick <username>".into();
            }
            match queries::get_account_by_username(&state.pool, parts[1]).await {
                Ok(acc) => {
                    let count = queries::kill_all_sessions_for_account(&state.pool, acc.id)
                        .await
                        .unwrap_or(0);
                    state.tracker.kill_account_sessions(acc.id);
                    format!("✅ Kicked {} sessions for `{}`", count, acc.username)
                }
                Err(_) => format!("❌ User `{}` not found", parts[1]),
            }
        }

        "/lock" => {
            if parts.len() < 2 {
                return "Usage: /lock <username>".into();
            }
            match queries::get_account_by_username(&state.pool, parts[1]).await {
                Ok(acc) => {
                    queries::update_account_status(&state.pool, acc.id, "locked")
                        .await
                        .ok();
                    state.tracker.kill_account_sessions(acc.id);
                    format!("🔒 Locked `{}`", acc.username)
                }
                Err(_) => format!("❌ User not found"),
            }
        }

        "/unlock" => {
            if parts.len() < 2 {
                return "Usage: /unlock <username>".into();
            }
            match queries::get_account_by_username(&state.pool, parts[1]).await {
                Ok(acc) => {
                    queries::update_account_status(&state.pool, acc.id, "active")
                        .await
                        .ok();
                    format!("✅ Unlocked `{}`", acc.username)
                }
                Err(_) => format!("❌ User not found"),
            }
        }

        "/info" => {
            if parts.len() < 2 {
                return "Usage: /info <username>".into();
            }
            match queries::get_account_by_username(&state.pool, parts[1]).await {
                Ok(acc) => {
                    let sessions = state.tracker.sessions_for_account(acc.id).len();
                    format!(
                        "👤 {}\nProtocol: {}\nStatus: {}\nUsed: {} / {}\nSessions: {}\nExpired: {}",
                        acc.username,
                        acc.protocol,
                        acc.status,
                        format_bytes(acc.used_bytes),
                        if acc.quota_bytes == 0 {
                            "∞".into()
                        } else {
                            format_bytes(acc.quota_bytes)
                        },
                        sessions,
                        acc.expired_at
                    )
                }
                Err(_) => format!("❌ User not found"),
            }
        }

        _ => "Unknown command. Use /help".into(),
    }
}

async fn handle_status(state: &AppState) -> String {
    match queries::get_server_stats(&state.pool).await {
        Ok(s) => format!(
            "📊 KatsuTunnel Status\n\n👥 Accounts: {}\n✅ Active: {}\n❌ Expired: {}\n🔒 Locked: {}\n🔌 Live Sessions: {}\n📥 RX Today: {}\n📤 TX Today: {}",
            s.total_accounts,
            s.active_accounts,
            s.expired_accounts,
            s.locked_accounts,
            state.tracker.total_sessions(),
            format_bytes(s.total_rx_today),
            format_bytes(s.total_tx_today),
        ),
        Err(e) => format!("❌ Error: {e}"),
    }
}

async fn handle_list(state: &AppState) -> String {
    let q = PaginationQuery {
        page: Some(1),
        limit: Some(20),
        protocol: None,
        status: Some("active".into()),
        search: None,
    };
    match queries::list_accounts(&state.pool, &q).await {
        Ok((accounts, total)) => {
            let mut out = format!("👥 Active accounts ({total}):\n");
            for acc in &accounts {
                let sessions = state.tracker.sessions_for_account(acc.id).len();
                out.push_str(&format!(
                    "• {} [{}] exp:{} sess:{}\n",
                    acc.username,
                    acc.protocol,
                    &acc.expired_at[..10],
                    sessions
                ));
            }
            out
        }
        Err(e) => format!("❌ Error: {e}"),
    }
}

fn help_text() -> String {
    "🤖 KatsuTunnel Bot\n\n\
    /status — Server stats\n\
    /listuser — List active users\n\
    /adduser <user> <pass> <proto> <days> [quota_gb]\n\
    /deluser <username>\n\
    /extend <username> <days>\n\
    /kick <username> — Force disconnect\n\
    /lock <username>\n\
    /unlock <username>\n\
    /info <username>\n\
    /help — Show this"
        .into()
}

// ─────────────────────────────────────────────
// Telegram API Types & Helpers
// ─────────────────────────────────────────────
#[derive(serde::Deserialize)]
struct TgUpdate {
    update_id: i64,
    message: Option<TgMessage>,
}

#[derive(serde::Deserialize)]
struct TgMessage {
    text: Option<String>,
    chat: TgChat,
}

#[derive(serde::Deserialize)]
struct TgChat {
    id: i64,
}

async fn get_updates(
    client: &reqwest::Client,
    token: &str,
    offset: i64,
) -> anyhow::Result<Vec<TgUpdate>> {
    let url = format!(
        "https://api.telegram.org/bot{}/getUpdates?offset={}&timeout=30",
        token, offset
    );
    let resp = client.get(&url).send().await?;
    let json: serde_json::Value = resp.json().await?;
    if json["ok"].as_bool() != Some(true) {
        return Ok(vec![]);
    }
    let updates: Vec<TgUpdate> = serde_json::from_value(json["result"].clone()).unwrap_or_default();
    Ok(updates)
}

async fn send_message(
    client: &reqwest::Client,
    token: &str,
    chat_id: &str,
    text: &str,
) -> anyhow::Result<()> {
    let url = format!("https://api.telegram.org/bot{}/sendMessage", token);
    client
        .post(&url)
        .json(&serde_json::json!({
            "chat_id": chat_id,
            "text": text,
            "parse_mode": "Markdown"
        }))
        .send()
        .await?;
    Ok(())
}
