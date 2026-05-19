use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::api::AppState;
use crate::db::queries;
use crate::error::ApiResult;

/// GET /api/v1/stats
pub async fn server_stats(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let db_stats = queries::get_server_stats(&state.pool).await?;
    let live_sessions = state.tracker.total_sessions();

    Ok(Json(json!({
        "success": true,
        "data": {
            "total_accounts": db_stats.total_accounts,
            "active_accounts": db_stats.active_accounts,
            "expired_accounts": db_stats.expired_accounts,
            "locked_accounts": db_stats.locked_accounts,
            "active_sessions_db": db_stats.active_sessions,
            "active_sessions_live": live_sessions,
            "bandwidth_today": {
                "rx_bytes": db_stats.total_rx_today,
                "tx_bytes": db_stats.total_tx_today,
                "rx_human": crate::utils::format::format_bytes(db_stats.total_rx_today),
                "tx_human": crate::utils::format::format_bytes(db_stats.total_tx_today)
            }
        }
    })))
}

/// GET /api/v1/stats/sessions
pub async fn all_sessions(State(state): State<Arc<AppState>>) -> ApiResult<Json<Value>> {
    let snapshot = state.tracker.snapshot();
    Ok(Json(
        json!({ "success": true, "data": snapshot, "count": snapshot.len() }),
    ))
}

/// GET /api/v1/stats/bandwidth/:id
pub async fn bandwidth_history(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let rows = queries::list_bandwidth_history(&state.pool, id, 30).await?;

    let data: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "date": r.log_date,
                "rx_bytes": r.rx_bytes,
                "tx_bytes": r.tx_bytes,
                "rx_human": crate::utils::format::format_bytes(r.rx_bytes),
                "tx_human": crate::utils::format::format_bytes(r.tx_bytes)
            })
        })
        .collect();

    Ok(Json(json!({ "success": true, "data": data })))
}
