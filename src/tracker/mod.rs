use dashmap::DashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use tokio::sync::broadcast;

/// In-memory session entry for realtime tracking
#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub account_id: i64,
    pub username: String,
    pub protocol: String,
    pub transport: Option<String>,
    pub ip_address: String,
    pub device_id: Option<String>,
    pub connected_at: std::time::Instant,
    pub rx_bytes: Arc<AtomicI64>,
    pub tx_bytes: Arc<AtomicI64>,
}

/// Broadcast event when a session is forcefully killed
#[derive(Debug, Clone)]
pub struct KillSignal {
    pub session_id: String,
}

#[derive(Debug, Clone)]
pub struct SessionTracker {
    /// session_id -> SessionEntry
    pub sessions: Arc<DashMap<String, SessionEntry>>,
    /// Kill channel for force-disconnect
    kill_tx: broadcast::Sender<KillSignal>,
}

impl SessionTracker {
    pub fn new() -> Self {
        let (kill_tx, _) = broadcast::channel(256);
        Self {
            sessions: Arc::new(DashMap::new()),
            kill_tx,
        }
    }

    pub fn insert(&self, session_id: String, entry: SessionEntry) {
        self.sessions.insert(session_id, entry);
    }

    pub fn remove(&self, session_id: &str) -> Option<(String, SessionEntry)> {
        self.sessions.remove(session_id)
    }

    pub fn add_bandwidth(&self, session_id: &str, rx: i64, tx: i64) {
        if let Some(entry) = self.sessions.get(session_id) {
            entry.rx_bytes.fetch_add(rx, Ordering::Relaxed);
            entry.tx_bytes.fetch_add(tx, Ordering::Relaxed);
        }
    }

    /// Get all sessions for a specific account
    pub fn sessions_for_account(&self, account_id: i64) -> Vec<(String, SessionEntry)> {
        self.sessions
            .iter()
            .filter(|e| e.value().account_id == account_id)
            .map(|e| (e.key().clone(), e.value().clone()))
            .collect()
    }

    /// Count distinct IPs for an account
    pub fn active_ip_count(&self, account_id: i64) -> usize {
        let ips: std::collections::HashSet<&str> = self
            .sessions
            .iter()
            .filter(|e| e.value().account_id == account_id && e.value().is_alive())
            .map(|e| {
                // Safe to transmute lifetime since we hold the ref
                unsafe {
                    std::mem::transmute::<&str, &str>(e.value().ip_address.as_str())
                }
            })
            .collect();
        ips.len()
    }

    /// Send kill signal for a session
    pub fn kill_session(&self, session_id: &str) {
        let _ = self.kill_tx.send(KillSignal { session_id: session_id.to_string() });
    }

    /// Kill all sessions for an account
    pub fn kill_account_sessions(&self, account_id: i64) {
        let ids: Vec<String> = self
            .sessions
            .iter()
            .filter(|e| e.value().account_id == account_id)
            .map(|e| e.key().clone())
            .collect();
        for id in ids {
            self.kill_session(&id);
        }
    }

    /// Subscribe to kill signals (used by protocol handlers)
    pub fn subscribe_kills(&self) -> broadcast::Receiver<KillSignal> {
        self.kill_tx.subscribe()
    }

    /// Total active sessions
    pub fn total_sessions(&self) -> usize {
        self.sessions.len()
    }

    /// Snapshot for dashboard
    pub fn snapshot(&self) -> Vec<SessionSnapshot> {
        self.sessions
            .iter()
            .map(|e| SessionSnapshot {
                session_id: e.key().clone(),
                account_id: e.value().account_id,
                username: e.value().username.clone(),
                protocol: e.value().protocol.clone(),
                transport: e.value().transport.clone(),
                ip_address: e.value().ip_address.clone(),
                device_id: e.value().device_id.clone(),
                duration_secs: e.value().connected_at.elapsed().as_secs() as i64,
                rx_bytes: e.value().rx_bytes.load(Ordering::Relaxed),
                tx_bytes: e.value().tx_bytes.load(Ordering::Relaxed),
            })
            .collect()
    }
}

impl Default for SessionTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionEntry {
    pub fn is_alive(&self) -> bool {
        // Session is alive if seen within 30 seconds (updated by ping or traffic)
        // This is a placeholder; real staleness detection is in the manager
        true
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SessionSnapshot {
    pub session_id: String,
    pub account_id: i64,
    pub username: String,
    pub protocol: String,
    pub transport: Option<String>,
    pub ip_address: String,
    pub device_id: Option<String>,
    pub duration_secs: i64,
    pub rx_bytes: i64,
    pub tx_bytes: i64,
}
