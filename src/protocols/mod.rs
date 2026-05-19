pub mod noobzvpn;
pub mod shadowsocks;
pub mod ssh;
pub mod udpzivpn;
/// Protocol handler registry
/// Each protocol module provides:
///   - config generation (for Xray JSON / service configs)
///   - user CRUD hooks (zero-restart add/remove via Xray API)
///   - connection info builder
pub mod xray;

pub use xray::XrayManager;
