use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::api::AppState;
use crate::db::models::Webhook;
use crate::error::{ApiResult, AppError};

#[derive(Debug, Deserialize)]
pub struct CreateWebhookRequest {
    pub url: String,
    pub secret: String,
    pub events: Vec<String>,
}

/// GET /api/v1/webhooks
pub async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let rows = sqlx::query_as::<_, Webhook>("SELECT * FROM webhooks ORDER BY id DESC")
        .fetch_all(&state.pool)
        .await?;
    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "url": r.url,
                "events": r.events,
                "is_active": r.is_active,
                "created_at": r.created_at
            })
        })
        .collect();
    Ok(Json(json!({ "success": true, "data": data })))
}

/// POST /api/v1/webhooks
pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateWebhookRequest>,
) -> ApiResult<Json<Value>> {
    let events = serde_json::to_string(&req.events).unwrap();
    let id: i64 =
        sqlx::query_scalar("INSERT INTO webhooks(url, secret, events) VALUES(?,?,?) RETURNING id")
            .bind(req.url)
            .bind(req.secret)
            .bind(events)
            .fetch_one(&state.pool)
            .await?;
    Ok(Json(json!({ "success": true, "id": id })))
}

/// DELETE /api/v1/webhooks/:id
pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    sqlx::query("DELETE FROM webhooks WHERE id=?")
        .bind(id)
        .execute(&state.pool)
        .await?;
    Ok(Json(json!({ "success": true })))
}

// Billing callback (receive from external billing).
// This route currently sits behind JWT auth in api::build_router; keep signature support for deployments
// that expose the callback through a separate public router in the future.
#[derive(Debug, Deserialize)]
pub struct BillingCallback {
    pub action: String,
    pub username: String,
    pub password: Option<String>,
    pub protocol: Option<String>,
    pub transport: Option<String>,
    pub days: Option<i64>,
    pub quota_gb: Option<f64>,
    pub max_ip: Option<i64>,
    pub note: Option<String>,
    pub signature: Option<String>,
}

/// POST /api/v1/callback/billing
pub async fn billing_callback(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BillingCallback>,
) -> ApiResult<Json<Value>> {
    match req.action.as_str() {
        "create" => {
            let create_req = crate::db::models::CreateAccountRequest {
                username: req.username.clone(),
                password: req
                    .password
                    .unwrap_or_else(|| crate::utils::crypto::generate_password(12)),
                protocol: req.protocol.unwrap_or_else(|| "ssh".into()),
                transport: req.transport,
                quota_gb: req.quota_gb,
                max_ip: req.max_ip,
                days: req.days.unwrap_or(30),
                note: req.note,
            };
            let acc = crate::db::queries::create_account(&state.pool, &create_req).await?;
            Ok(Json(
                json!({ "success": true, "action": "created", "id": acc.id }),
            ))
        }
        "extend" => {
            let acc =
                crate::db::queries::get_account_by_username(&state.pool, &req.username).await?;
            let days = req.days.unwrap_or(30);
            crate::db::queries::extend_account(&state.pool, acc.id, days).await?;
            Ok(Json(json!({ "success": true, "action": "extended" })))
        }
        "delete" => {
            let acc =
                crate::db::queries::get_account_by_username(&state.pool, &req.username).await?;
            state.tracker.kill_account_sessions(acc.id);
            crate::db::queries::delete_account(&state.pool, acc.id).await?;
            Ok(Json(json!({ "success": true, "action": "deleted" })))
        }
        "reset_quota" => {
            let acc =
                crate::db::queries::get_account_by_username(&state.pool, &req.username).await?;
            crate::db::queries::reset_quota(&state.pool, acc.id).await?;
            Ok(Json(json!({ "success": true, "action": "quota_reset" })))
        }
        other => Err(AppError::BadRequest(format!("Unknown action: {other}"))),
    }
}
