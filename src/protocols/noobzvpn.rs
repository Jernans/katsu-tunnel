/// NoobzVPN protocol handler
/// NoobzVPN uses a simple TCP proxy with username/password auth
use anyhow::Result;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, info, warn};

use crate::api::AppState;
use crate::db::queries;
use crate::tracker::{SessionEntry, SessionTracker};
use crate::utils::crypto::generate_session_id;

const NOOBZ_BANNER: &[u8] =
    b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n";

pub async fn run_server(state: Arc<AppState>) -> Result<()> {
    let addr = format!("0.0.0.0:{}", state.config.noobzvpn_port);
    let listener = TcpListener::bind(&addr).await?;
    info!("NoobzVPN listening on {}", addr);

    loop {
        let (stream, peer) = listener.accept().await?;
        let state = state.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_client(stream, peer.ip().to_string(), state).await {
                debug!("NoobzVPN client error: {e}");
            }
        });
    }
}

async fn handle_client(mut stream: TcpStream, ip: String, state: Arc<AppState>) -> Result<()> {
    // Read initial handshake (NoobzVPN sends username:password\n)
    let mut buf = [0u8; 512];
    let n = stream.read(&mut buf).await?;
    if n == 0 {
        return Ok(());
    }

    let handshake = String::from_utf8_lossy(&buf[..n]);
    let parts: Vec<&str> = handshake.trim().splitn(2, ':').collect();
    if parts.len() < 2 {
        stream.write_all(b"AUTH_FAIL\n").await.ok();
        return Ok(());
    }

    let (username, password) = (parts[0], parts[1]);

    // Validate
    let acc = match queries::get_account_by_username(&state.pool, username).await {
        Ok(a) => a,
        Err(_) => {
            stream.write_all(b"AUTH_FAIL\n").await.ok();
            return Ok(());
        }
    };

    if !crate::utils::crypto::verify_password(password, &acc.password) || !acc.is_active() {
        stream.write_all(b"AUTH_FAIL\n").await.ok();
        return Ok(());
    }

    // Check IP limit
    let ip_count = state.tracker.active_ip_count(acc.id);
    if ip_count >= acc.max_ip as usize {
        stream.write_all(b"IP_LIMIT\n").await.ok();
        warn!("NoobzVPN: {} exceeded IP limit", username);
        return Ok(());
    }

    stream.write_all(b"AUTH_OK\n").await?;

    // Register session
    let session_id = generate_session_id();
    let entry = SessionEntry {
        account_id: acc.id,
        username: username.to_string(),
        protocol: "noobz".into(),
        transport: None,
        ip_address: ip.clone(),
        device_id: None,
        connected_at: std::time::Instant::now(),
        rx_bytes: Arc::new(std::sync::atomic::AtomicI64::new(0)),
        tx_bytes: Arc::new(std::sync::atomic::AtomicI64::new(0)),
    };

    state.tracker.insert(session_id.clone(), entry);
    queries::create_session(&state.pool, acc.id, &session_id, "noobz", None, &ip, None)
        .await
        .ok();

    info!("NoobzVPN: {} connected from {}", username, ip);

    // Subscribe to kill channel
    let mut kill_rx = state.tracker.subscribe_kills();
    let sid_clone = session_id.clone();

    // Proxy to target backend (127.0.0.1:22 or custom)
    let backend = format!("127.0.0.1:{}", state.config.ssh_port);
    let mut backend_stream = match TcpStream::connect(&backend).await {
        Ok(s) => s,
        Err(e) => {
            warn!("NoobzVPN: backend connect failed: {e}");
            state.tracker.remove(&session_id);
            return Ok(());
        }
    };

    let (mut client_rx, mut client_tx) = stream.into_split();
    let (mut back_rx, mut back_tx) = backend_stream.into_split();

    let tracker = state.tracker.clone();
    let sid_for_bw = session_id.clone();

    let t1 = tokio::spawn(async move {
        let mut buf = vec![0u8; 8192];
        loop {
            match back_rx.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    tracker.add_bandwidth(&sid_for_bw, 0, n as i64);
                    if client_tx.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    let sid_for_kill = sid_clone.clone();
    let t2 = tokio::spawn(async move {
        let mut buf = vec![0u8; 8192];
        loop {
            tokio::select! {
                result = client_rx.read(&mut buf) => {
                    match result {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if back_tx.write_all(&buf[..n]).await.is_err() { break; }
                        }
                    }
                }
                Ok(kill) = kill_rx.recv() => {
                    if kill.session_id == sid_for_kill { break; }
                }
            }
        }
    });

    tokio::select! { _ = t1 => {} _ = t2 => {} }

    state.tracker.remove(&session_id);
    queries::close_session(&state.pool, &session_id, 0, 0)
        .await
        .ok();
    info!("NoobzVPN: {} disconnected", username);

    Ok(())
}
