pub mod accounts;
pub mod auth;
pub mod sessions;
pub mod stats;
pub mod webhooks;
pub mod ws_proxy;

use crate::config::AppConfig;
use crate::db::Pool;
use crate::tracker::SessionTracker;
use axum::{
    middleware,
    routing::{delete, get, patch, post, put},
    Router,
};
use reqwest::Client;
use std::sync::Arc;
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};

// ─────────────────────────────────────────────
// AppState — shared across all handlers
// ─────────────────────────────────────────────
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub pool: Pool,
    pub tracker: Arc<SessionTracker>,
    pub http_client: Client,
}

impl AppState {
    pub async fn new(config: Arc<AppConfig>, pool: Pool) -> anyhow::Result<Self> {
        Ok(Self {
            config,
            pool,
            tracker: Arc::new(SessionTracker::new()),
            http_client: Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()?,
        })
    }

    /// Fire a webhook event (non-blocking)
    pub async fn fire_event(&self, event: &str, payload: serde_json::Value) {
        let pool = self.pool.clone();
        let client = self.http_client.clone();
        let event = event.to_string();

        tokio::spawn(async move {
            if let Ok(hooks) = crate::db::queries::get_active_webhooks(&pool).await {
                for hook in hooks {
                    let events: Vec<String> =
                        serde_json::from_str(&hook.events).unwrap_or_default();
                    if !events.contains(&event) && !events.contains(&"*".to_string()) {
                        continue;
                    }

                    let body = serde_json::json!({
                        "event": event,
                        "timestamp": chrono::Utc::now().to_rfc3339(),
                        "data": payload
                    });
                    let body_str = body.to_string();
                    let sig = crate::utils::crypto::hmac_sha256_hex(&hook.secret, &body_str);

                    client
                        .post(&hook.url)
                        .header("Content-Type", "application/json")
                        .header("X-KatsuTunnel-Signature", format!("sha256={}", sig))
                        .body(body_str)
                        .send()
                        .await
                        .ok();
                }
            }
        });
    }
}

// ─────────────────────────────────────────────
// Router
// ─────────────────────────────────────────────
pub fn build_router(state: Arc<AppState>) -> Router {
    let api = Router::new()
        // Auth
        .route("/auth/token", post(auth::issue_jwt))
        // Accounts
        .route("/accounts", get(accounts::list).post(accounts::create))
        .route(
            "/accounts/:id",
            get(accounts::get_one)
                .put(accounts::update)
                .delete(accounts::remove),
        )
        .route("/accounts/:id/extend", post(accounts::extend))
        .route("/accounts/:id/reset-quota", post(accounts::reset_quota))
        .route("/accounts/:id/lock", post(accounts::lock))
        .route("/accounts/:id/unlock", post(accounts::unlock))
        .route("/accounts/:id/kick", post(accounts::kick))
        .route("/accounts/:id/sessions", get(sessions::for_account))
        // Stats
        .route("/stats", get(stats::server_stats))
        .route("/stats/sessions", get(stats::all_sessions))
        .route("/stats/bandwidth/:id", get(stats::bandwidth_history))
        // Webhooks
        .route("/webhooks", get(webhooks::list).post(webhooks::create))
        .route("/webhooks/:id", delete(webhooks::remove))
        // Webhook billing callback receiver
        .route("/callback/billing", post(webhooks::billing_callback))
        // Auth middleware
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            auth::require_auth,
        ));

    Router::new()
        .nest("/api/v1", api)
        // Web dashboard
        .route("/", get(dashboard))
        .route("/dashboard", get(dashboard))
        // Static files
        .nest_service("/static", tower_http::services::ServeDir::new("static"))
        // WebSocket proxy relay (SSH-WS)
        .route("/ws", get(ws_proxy::ws_handler))
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .layer(CompressionLayer::new())
        .with_state(state)
}

async fn dashboard() -> axum::response::Html<String> {
    let html = crate::dashboard::render_dashboard();
    axum::response::Html(html)
}
