use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::api::AppState;
use crate::db::queries;
use crate::error::ApiResult;

/// GET /api/v1/accounts/:id/sessions
pub async fn for_account(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let db_sessions = queries::get_active_sessions_for_account(&state.pool, id).await?;
    let live = state.tracker.sessions_for_account(id);

    let data: Vec<Value> = db_sessions
        .iter()
        .map(|s| {
            let live_bw = live.iter().find(|(sid, _)| sid == &s.session_id);
            let (rx_live, tx_live) = live_bw
                .map(|(_, e)| {
                    (
                        e.rx_bytes.load(std::sync::atomic::Ordering::Relaxed),
                        e.tx_bytes.load(std::sync::atomic::Ordering::Relaxed),
                    )
                })
                .unwrap_or((0, 0));

            json!({
                "session_id": s.session_id,
                "protocol": s.protocol,
                "transport": s.transport,
                "ip_address": s.ip_address,
                "device_id": s.device_id,
                "connected_at": s.connected_at,
                "last_seen": s.last_seen,
                "rx_bytes": s.rx_bytes + rx_live,
                "tx_bytes": s.tx_bytes + tx_live,
                "rx_human": crate::utils::format::format_bytes(s.rx_bytes + rx_live),
                "tx_human": crate::utils::format::format_bytes(s.tx_bytes + tx_live),
            })
        })
        .collect();

    Ok(Json(json!({ "success": true, "data": data })))
}
