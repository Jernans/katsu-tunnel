use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::api::AppState;
use crate::db::{models::*, queries};
use crate::error::{ApiResult, AppError};
use tracing::warn;

fn ok<T: serde::Serialize>(data: T) -> Json<Value> {
    Json(json!({ "success": true, "data": data }))
}

fn ok_msg(msg: &str) -> Json<Value> {
    Json(json!({ "success": true, "message": msg }))
}

/// GET /api/v1/accounts
pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(q): Query<PaginationQuery>,
) -> ApiResult<Json<Value>> {
    let (accounts, total) = queries::list_accounts(&state.pool, &q).await?;
    let page = q.page.unwrap_or(1);
    let limit = q.limit.unwrap_or(50);

    // Enrich with active session count
    let enriched: Vec<AccountResponse> = accounts
        .into_iter()
        .map(|acc| {
            let active = state.tracker.sessions_for_account(acc.id).len() as i64;
            let quota_remaining = acc.quota_remaining();
            AccountResponse {
                id: acc.id,
                uuid: acc.uuid,
                username: acc.username,
                protocol: acc.protocol,
                transport: acc.transport,
                status: acc.status,
                quota_bytes: acc.quota_bytes,
                used_bytes: acc.used_bytes,
                quota_remaining,
                max_ip: acc.max_ip,
                active_sessions: active,
                created_at: acc.created_at,
                expired_at: acc.expired_at,
                note: acc.note,
            }
        })
        .collect();

    Ok(Json(json!({
        "success": true,
        "data": enriched,
        "total": total,
        "page": page,
        "limit": limit,
        "pages": ((total as f64) / (limit as f64)).ceil() as i64
    })))
}

/// POST /api/v1/accounts
pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateAccountRequest>,
) -> ApiResult<Json<Value>> {
    if req.username.len() < 3 || req.username.len() > 32 {
        return Err(AppError::BadRequest("Username must be 3-32 chars".into()));
    }
    if req.days < 1 {
        return Err(AppError::BadRequest("days must be >= 1".into()));
    }

    validate_protocol_transport(&req.protocol, req.transport.as_deref())?;

    let acc = queries::create_account(&state.pool, &req).await?;

    if let Err(e) = sync_xray_add(&state, &acc).await {
        let _ = queries::delete_account(&state.pool, acc.id).await;
        return Err(AppError::Internal(anyhow::anyhow!(
            "Failed to sync Xray config: {e}"
        )));
    }

    // Fire webhook
    state
        .fire_event(
            "account.created",
            json!({
                "id": acc.id,
                "username": acc.username,
                "protocol": acc.protocol,
                "expired_at": acc.expired_at
            }),
        )
        .await;

    // Build connection info response
    let info = build_connection_info(&acc, &state);

    Ok(Json(json!({
        "success": true,
        "data": {
            "account": {
                "id": acc.id,
                "uuid": acc.uuid,
                "username": acc.username,
                "protocol": acc.protocol,
                "transport": acc.transport,
                "status": acc.status,
                "expired_at": acc.expired_at,
                "quota_bytes": acc.quota_bytes,
                "max_ip": acc.max_ip
            },
            "connection": info
        }
    })))
}

/// GET /api/v1/accounts/:id
pub async fn get_one(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let acc = queries::get_account_by_id(&state.pool, id).await?;
    let active = state.tracker.sessions_for_account(acc.id).len() as i64;
    let sessions = state.tracker.sessions_for_account(acc.id);
    let quota_remaining = acc.quota_remaining();

    Ok(Json(json!({
        "success": true,
        "data": {
            "id": acc.id,
            "uuid": acc.uuid,
            "username": acc.username,
            "protocol": acc.protocol,
            "transport": acc.transport,
            "status": acc.status,
            "quota_bytes": acc.quota_bytes,
            "used_bytes": acc.used_bytes,
            "quota_remaining": quota_remaining,
            "max_ip": acc.max_ip,
            "active_sessions": active,
            "created_at": acc.created_at,
            "expired_at": acc.expired_at,
            "note": acc.note,
            "connection": build_connection_info(&acc, &state)
        }
    })))
}

/// PUT /api/v1/accounts/:id
pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(req): Json<UpdateAccountRequest>,
) -> ApiResult<Json<Value>> {
    let acc = queries::update_account(&state.pool, id, &req).await?;
    if req.status.as_deref() == Some("locked")
        || req.status.as_deref() == Some("expired")
        || req.status.as_deref() == Some("suspended")
    {
        if let Err(e) = sync_xray_remove(&state, &acc).await {
            warn!("Failed to remove locked/expired account from Xray: {e}");
        }
    } else if req.status.as_deref() == Some("active") {
        if let Err(e) = sync_xray_add(&state, &acc).await {
            return Err(AppError::Internal(anyhow::anyhow!(
                "Failed to sync Xray config: {e}"
            )));
        }
    }
    state
        .fire_event(
            "account.updated",
            json!({ "id": acc.id, "username": acc.username }),
        )
        .await;
    Ok(ok(acc))
}

/// DELETE /api/v1/accounts/:id
pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let acc = queries::get_account_by_id(&state.pool, id).await?;
    // Kill active sessions first
    state.tracker.kill_account_sessions(id);
    queries::kill_all_sessions_for_account(&state.pool, id).await?;
    if let Err(e) = sync_xray_remove(&state, &acc).await {
        warn!("Failed to remove account from Xray before DB delete: {e}");
    }
    queries::delete_account(&state.pool, id).await?;
    state
        .fire_event(
            "account.deleted",
            json!({ "id": id, "username": acc.username }),
        )
        .await;
    Ok(ok_msg("Account deleted"))
}

/// POST /api/v1/accounts/:id/extend
pub async fn extend(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(req): Json<ExtendAccountRequest>,
) -> ApiResult<Json<Value>> {
    if req.days < 1 {
        return Err(AppError::BadRequest("days must be >= 1".into()));
    }
    let acc = queries::extend_account(&state.pool, id, req.days).await?;
    state
        .fire_event(
            "account.extended",
            json!({
                "id": acc.id,
                "username": acc.username,
                "expired_at": acc.expired_at,
                "added_days": req.days
            }),
        )
        .await;
    Ok(ok(acc))
}

/// POST /api/v1/accounts/:id/reset-quota
pub async fn reset_quota(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    queries::reset_quota(&state.pool, id).await?;
    Ok(ok_msg("Quota reset successfully"))
}

/// POST /api/v1/accounts/:id/lock
pub async fn lock(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let acc = queries::get_account_by_id(&state.pool, id).await?;
    queries::update_account_status(&state.pool, id, "locked").await?;
    if let Err(e) = sync_xray_remove(&state, &acc).await {
        warn!("Failed to remove locked account from Xray: {e}");
    }
    state.tracker.kill_account_sessions(id);
    queries::kill_all_sessions_for_account(&state.pool, id).await?;
    Ok(ok_msg("Account locked and sessions killed"))
}

/// POST /api/v1/accounts/:id/unlock
pub async fn unlock(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    queries::update_account_status(&state.pool, id, "active").await?;
    let acc = queries::get_account_by_id(&state.pool, id).await?;
    if let Err(e) = sync_xray_add(&state, &acc).await {
        return Err(AppError::Internal(anyhow::anyhow!(
            "Failed to sync Xray config: {e}"
        )));
    }
    Ok(ok_msg("Account unlocked"))
}

/// POST /api/v1/accounts/:id/kick  (force disconnect all sessions)
pub async fn kick(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let count = queries::kill_all_sessions_for_account(&state.pool, id).await?;
    state.tracker.kill_account_sessions(id);
    Ok(Json(json!({
        "success": true,
        "message": format!("Kicked {} session(s)", count)
    })))
}

fn validate_protocol_transport(protocol: &str, transport: Option<&str>) -> ApiResult<()> {
    const PROTOCOLS: &[&str] = &["ssh", "vmess", "vless", "trojan", "ss", "noobz", "udpzivpn"];
    const TRANSPORTS: &[&str] = &["ws", "grpc", "nontls", "upgrade", "xhttp", "tcp"];
    if !PROTOCOLS.contains(&protocol) {
        return Err(AppError::BadRequest(format!(
            "Unsupported protocol: {protocol}"
        )));
    }
    if let Some(t) = transport {
        if !TRANSPORTS.contains(&t) {
            return Err(AppError::BadRequest(format!("Unsupported transport: {t}")));
        }
    }
    Ok(())
}

fn is_xray_account(acc: &crate::db::models::Account) -> bool {
    matches!(acc.protocol.as_str(), "vmess" | "vless" | "trojan")
}

async fn sync_xray_add(state: &AppState, acc: &crate::db::models::Account) -> anyhow::Result<()> {
    if !is_xray_account(acc) || acc.status != "active" {
        return Ok(());
    }
    let transport = acc.transport.as_deref().unwrap_or("ws");
    let xray = crate::protocols::xray::XrayManager::new(&state.config);
    xray.add_user(transport, &acc.protocol, &acc.uuid, &acc.username)
        .await
}

async fn sync_xray_remove(
    state: &AppState,
    acc: &crate::db::models::Account,
) -> anyhow::Result<()> {
    if !is_xray_account(acc) {
        return Ok(());
    }
    let transport = acc.transport.as_deref().unwrap_or("ws");
    let xray = crate::protocols::xray::XrayManager::new(&state.config);
    xray.remove_user(transport, &acc.protocol, &acc.uuid).await
}

// ─────────────────────────────────────────────
// Helper: build connection info block
// ─────────────────────────────────────────────
fn build_connection_info(acc: &crate::db::models::Account, state: &AppState) -> serde_json::Value {
    let domain = &state.config.domain;
    let cfg = &state.config;

    match acc.protocol.as_str() {
        "ssh" => json!({
            "type": "SSH",
            "host": domain,
            "ports": {
                "openssh": cfg.ssh_port,
                "dropbear": cfg.dropbear_port,
                "websocket": cfg.ssh_ws_port,
                "slowdns": cfg.slowdns_port
            },
            "username": acc.username,
            "password": "(use your password)",
            "udpgw_port": cfg.udpzivpn_port,
            "ovpn_url": format!("http://{}/web/openvpn.zip", domain)
        }),
        "vmess" | "vless" | "trojan" => {
            let transport = acc.transport.as_deref().unwrap_or("ws");
            let port = match transport {
                "grpc" => cfg.xray_grpc_port,
                "nontls" => 80,
                "upgrade" => cfg.xray_upgrade_port,
                "xhttp" => cfg.xray_xhttp_port,
                _ => cfg.xray_ws_port,
            };
            let path = match transport {
                "grpc" => format!("{}-grpc", acc.protocol),
                "nontls" => format!("/{}-nontls", acc.protocol),
                "upgrade" => format!("/{}-upgrade", acc.protocol),
                "xhttp" => format!("/{}-xhttp", acc.protocol),
                _ => format!("/{}-ws", acc.protocol),
            };
            json!({
                "type": acc.protocol.to_uppercase(),
                "host": domain,
                "port": port,
                "uuid": acc.uuid,
                "transport": transport,
                "tls": transport != "nontls",
                "sni": domain,
                "path": path,
                "username": acc.username
            })
        }
        "ss" => json!({
            "type": "Shadowsocks",
            "host": domain,
            "port": cfg.ss_port,
            "method": cfg.ss_method,
            "password": "(use your password)"
        }),
        "noobz" => json!({
            "type": "NoobzVPN",
            "host": domain,
            "port": cfg.noobzvpn_port,
            "username": acc.username,
            "password": "(use your password)"
        }),
        "udpzivpn" => json!({
            "type": "UDP-ZIVPN",
            "host": domain,
            "port": cfg.udpzivpn_port,
            "username": acc.username
        }),
        _ => json!({ "type": acc.protocol }),
    }
}
