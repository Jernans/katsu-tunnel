/// SSH WebSocket Relay
/// Upgrades HTTP→WS then pipes to local SSH/Dropbear port
use axum::{
    extract::{
        ws::{Message, WebSocket},
        ConnectInfo, State, WebSocketUpgrade,
    },
    response::Response,
};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::{debug, info, warn};

use crate::api::AppState;

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let target_port = state.config.dropbear_port;
    let target_addr = format!("127.0.0.1:{}", target_port);
    let client_ip = addr.ip().to_string();

    ws.on_upgrade(move |socket| handle_ws(socket, target_addr, client_ip))
}

async fn handle_ws(ws: WebSocket, target: String, client_ip: String) {
    info!("SSH-WS: {} connecting to {}", client_ip, target);

    let tcp = match TcpStream::connect(&target).await {
        Ok(s) => s,
        Err(e) => {
            warn!("SSH-WS: failed to connect backend {}: {}", target, e);
            return;
        }
    };

    let (mut ws_tx, mut ws_rx) = futures_util::StreamExt::split(ws);
    let (mut tcp_rx, mut tcp_tx) = tcp.into_split();

    let t1 = tokio::spawn(async move {
        let mut buf = [0u8; 8192];
        loop {
            match tcp_rx.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if futures_util::SinkExt::send(
                        &mut ws_tx,
                        Message::Binary(buf[..n].to_vec()),
                    )
                    .await
                    .is_err()
                    {
                        break;
                    }
                }
            }
        }
    });

    let t2 = tokio::spawn(async move {
        while let Some(msg) = futures_util::StreamExt::next(&mut ws_rx).await {
            match msg {
                Ok(Message::Binary(data)) => {
                    if tcp_tx.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Ok(Message::Close(_)) | Err(_) => break,
                _ => {}
            }
        }
    });

    tokio::select! {
        _ = t1 => {}
        _ = t2 => {}
    }

    debug!("SSH-WS: {} disconnected", client_ip);
}
