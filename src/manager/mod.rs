use crate::api::AppState;
use crate::db::queries;
use crate::tracker::SessionTracker;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::time::{interval, Duration};
use tracing::{error, info, warn};

pub struct AccountManager {
    state: Arc<AppState>,
}

impl AccountManager {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    pub async fn run(&self) -> anyhow::Result<()> {
        let mut expire_tick = interval(Duration::from_secs(
            self.state.config.expire_check_interval_secs,
        ));
        let mut bw_tick = interval(Duration::from_secs(
            self.state.config.bw_flush_interval_secs,
        ));
        let mut cleanup_tick =
            interval(Duration::from_secs(self.state.config.session_cleanup_secs));

        info!("AccountManager started");

        loop {
            tokio::select! {
                _ = expire_tick.tick() => {
                    if let Err(e) = self.check_expire().await { error!("expire check: {e}"); }
                    if let Err(e) = self.check_quota().await  { error!("quota check: {e}"); }
                }
                _ = bw_tick.tick() => {
                    if let Err(e) = self.flush_bandwidth().await { error!("bw flush: {e}"); }
                }
                _ = cleanup_tick.tick() => {
                    if let Err(e) = self.cleanup_stale_sessions().await { error!("cleanup: {e}"); }
                }
            }
        }
    }

    /// Mark expired accounts
    async fn check_expire(&self) -> anyhow::Result<()> {
        let expired = queries::get_expired_accounts(&self.state.pool).await?;
        for acc in expired {
            warn!(
                "Account '{}' expired — marking and disconnecting",
                acc.username
            );
            queries::update_account_status(&self.state.pool, acc.id, "expired").await?;
            self.state.tracker.kill_account_sessions(acc.id);
            queries::kill_all_sessions_for_account(&self.state.pool, acc.id).await?;
            // Trigger webhook
            self.state
                .fire_event(
                    "account.expired",
                    serde_json::json!({
                        "username": acc.username,
                        "expired_at": acc.expired_at
                    }),
                )
                .await;
        }
        Ok(())
    }

    /// Lock/disconnect quota-exceeded accounts
    async fn check_quota(&self) -> anyhow::Result<()> {
        let exceeded = queries::get_quota_exceeded_accounts(&self.state.pool).await?;
        for acc in exceeded {
            let action = &self.state.config.quota_lock_action;
            warn!(
                "Account '{}' exceeded quota — action: {}",
                acc.username, action
            );
            if action == "lock" {
                queries::update_account_status(&self.state.pool, acc.id, "locked").await?;
            }
            self.state.tracker.kill_account_sessions(acc.id);
            queries::kill_all_sessions_for_account(&self.state.pool, acc.id).await?;
            self.state
                .fire_event(
                    "account.quota_exceeded",
                    serde_json::json!({
                        "username": acc.username,
                        "used_bytes": acc.used_bytes,
                        "quota_bytes": acc.quota_bytes
                    }),
                )
                .await;
        }
        Ok(())
    }

    /// Flush in-memory bandwidth counters to DB
    async fn flush_bandwidth(&self) -> anyhow::Result<()> {
        let snapshot = self.state.tracker.sessions.iter().collect::<Vec<_>>();

        for entry in &snapshot {
            let rx = entry.value().rx_bytes.swap(0, Ordering::Relaxed);
            let tx = entry.value().tx_bytes.swap(0, Ordering::Relaxed);
            if rx == 0 && tx == 0 {
                continue;
            }

            let account_id = entry.value().account_id;
            // Update used_bytes on account
            queries::add_used_bytes(&self.state.pool, account_id, rx + tx)
                .await
                .ok();
            // Update daily log
            queries::flush_bandwidth(&self.state.pool, account_id, rx, tx)
                .await
                .ok();
        }
        Ok(())
    }

    /// Remove stale/inactive sessions from tracker
    async fn cleanup_stale_sessions(&self) -> anyhow::Result<()> {
        // Sessions inactive > 2x session_cleanup_secs are pruned from DB
        let cutoff = chrono::Utc::now()
            .checked_sub_signed(chrono::Duration::seconds(
                self.state.config.session_cleanup_secs as i64 * 2,
            ))
            .unwrap()
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();

        sqlx::query("UPDATE sessions SET is_active=0 WHERE is_active=1 AND last_seen < ?")
            .bind(cutoff)
            .execute(&self.state.pool)
            .await
            .ok();

        Ok(())
    }
}
