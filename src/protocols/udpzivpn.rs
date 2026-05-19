/// UDP ZIVPN / BadVPN udpgw protocol
/// Relays UDP over TCP for SSH/VPN clients
use anyhow::Result;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};
use tracing::{debug, info, warn};

use crate::api::AppState;

/// UDP-over-TCP relay (compatible with badvpn-udpgw protocol)
pub async fn run_server(state: Arc<AppState>) -> Result<()> {
    let addr = format!("0.0.0.0:{}", state.config.udpzivpn_port);
    let listener = TcpListener::bind(&addr).await?;
    info!("UDP-ZIVPN relay listening on {}", addr);

    loop {
        let (stream, peer) = listener.accept().await?;
        tokio::spawn(async move {
            if let Err(e) = handle_udpgw_client(stream, peer).await {
                debug!("UDP-ZIVPN error: {e}");
            }
        });
    }
}

/// badvpn-udpgw frame format:
/// [2 bytes: length][2 bytes: flags][2 bytes: addr_type][4/16 bytes: addr][2 bytes: port][payload]
async fn handle_udpgw_client(mut stream: tokio::net::TcpStream, peer: SocketAddr) -> Result<()> {
    let udp = Arc::new(UdpSocket::bind("0.0.0.0:0").await?);
    info!("UDP-ZIVPN: client {}", peer);

    let (mut reader, mut writer) = stream.into_split();
    let udp_recv = udp.clone();

    // TCP -> UDP direction
    let t1 = tokio::spawn(async move {
        let mut len_buf = [0u8; 2];
        loop {
            if reader.read_exact(&mut len_buf).await.is_err() {
                break;
            }
            let frame_len = u16::from_be_bytes(len_buf) as usize;
            if frame_len == 0 || frame_len > 65535 {
                break;
            }

            let mut frame = vec![0u8; frame_len];
            if reader.read_exact(&mut frame).await.is_err() {
                break;
            }

            // Parse destination (simplified IPv4 only)
            if frame.len() < 8 {
                continue;
            }
            let dest_ip = std::net::Ipv4Addr::new(frame[2], frame[3], frame[4], frame[5]);
            let dest_port = u16::from_be_bytes([frame[6], frame[7]]);
            let payload = &frame[8..];

            let dest = SocketAddr::from((dest_ip, dest_port));
            udp_recv.send_to(payload, dest).await.ok();
        }
    });

    // UDP -> TCP direction
    let t2 = tokio::spawn(async move {
        let mut buf = vec![0u8; 65536];
        loop {
            let (n, from) = match udp.recv_from(&mut buf).await {
                Ok(r) => r,
                Err(_) => break,
            };

            let payload = &buf[..n];
            let src_ip = match from.ip() {
                std::net::IpAddr::V4(ip) => ip.octets(),
                _ => continue,
            };
            let src_port = from.port().to_be_bytes();

            // Build response frame
            let mut frame = Vec::with_capacity(8 + payload.len());
            frame.extend_from_slice(&src_ip);
            frame.extend_from_slice(&src_port);
            frame.extend_from_slice(payload);

            let len = (frame.len() as u16).to_be_bytes();
            let mut packet = Vec::new();
            packet.extend_from_slice(&len);
            packet.extend_from_slice(&frame);

            if writer.write_all(&packet).await.is_err() {
                break;
            }
        }
    });

    tokio::select! { _ = t1 => {} _ = t2 => {} }
    debug!("UDP-ZIVPN: client {} disconnected", peer);
    Ok(())
}
