#!/bin/bash
# ============================================================
#   KatsuTunnel — One-Click Installer v1.0
#   Ubuntu 22.04 / Debian 11
#
#   Usage:
#     wget https://raw.githubusercontent.com/Jernans/katsu-tunnel/main/scripts/install.sh
#     chmod +x install.sh && ./install.sh
#
#   With domain arg:
#     ./install.sh vpn.example.com
# ============================================================
set -euo pipefail

# ─── Colors ───────────────────────────────────────────────
RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'
CYAN='\033[0;36m'; BLUE='\033[0;34m'; BOLD='\033[1m'; NC='\033[0m'

info()  { echo -e "  ${GREEN}[✔]${NC} $*"; }
warn()  { echo -e "  ${YELLOW}[!]${NC} $*"; }
error() { echo -e "  ${RED}[✘] ERROR:${NC} $*"; exit 1; }
step()  { echo -e "\n${CYAN}${BOLD}━━━ [${1}/${TOTAL_STEPS}] ${2} ━━━${NC}"; }
ok()    { echo -e "  ${GREEN}✔${NC} $*"; }

TOTAL_STEPS=10
GITHUB_REPO="${GITHUB_REPO:-Jernans/katsu-tunnel}"
XRAY_VERSION="1.8.10"
INSTALL_DIR="/opt/katsu-tunnel"
CONFIG_DIR="/etc/katsu-tunnel"
DATA_DIR="/var/lib/katsu-tunnel"
XRAY_DIR="/etc/xray"
SLOWDNS_DIR="/etc/slowdns"

# ─── Banner ───────────────────────────────────────────────
clear
echo -e "${CYAN}${BOLD}"
cat << 'BANNER'
  ██╗  ██╗ █████╗ ████████╗███████╗██╗   ██╗
  ██║ ██╔╝██╔══██╗╚══██╔══╝██╔════╝██║   ██║
  █████╔╝ ███████║   ██║   ███████╗██║   ██║
  ██╔═██╗ ██╔══██║   ██║   ╚════██║██║   ██║
  ██║  ██╗██║  ██║   ██║   ███████║╚██████╔╝
  ╚═╝  ╚═╝╚═╝  ╚═╝   ╚═╝   ╚══════╝ ╚═════╝
   T U N N E L   M A N A G E M E N T   v1.0
BANNER
echo -e "${NC}"
echo -e "  ${BLUE}SSH • VMess • VLess • Trojan • SS • SlowDNS • NoobzVPN • OVPN${NC}"
echo -e "  Supported: ${BOLD}Ubuntu 22.04${NC} | ${BOLD}Debian 11${NC}"
echo -e "\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n"

# ─── Root check ───────────────────────────────────────────
[[ $EUID -ne 0 ]] && error "Run as root: sudo bash install.sh"

# ─── OS detect ────────────────────────────────────────────
OS_ID=$(grep -oP '(?<=^ID=).+' /etc/os-release | tr -d '"')
OS_VER=$(grep -oP '(?<=^VERSION_ID=).+' /etc/os-release | tr -d '"')
ARCH=$(uname -m)
[[ "$OS_ID" != "ubuntu" && "$OS_ID" != "debian" ]] && error "Only Ubuntu 22.04 / Debian 11 supported"
[[ "$ARCH"  != "x86_64" ]] && error "Only x86_64 supported"
info "OS: $OS_ID $OS_VER ($ARCH)"

# ─── Domain ───────────────────────────────────────────────
DOMAIN="${1:-}"
if [[ -z "$DOMAIN" ]]; then
    echo -ne "  ${YELLOW}[?]${NC} Enter your domain (e.g. vpn.example.com): "
    read -r DOMAIN
fi
[[ -z "$DOMAIN" ]] && error "Domain is required"
[[ "$DOMAIN" =~ ^[a-zA-Z0-9][a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}$ ]] || error "Invalid domain: $DOMAIN"

# ─── SlowDNS NS ───────────────────────────────────────────
echo -ne "  ${YELLOW}[?]${NC} SlowDNS NS subdomain [default: ns.${DOMAIN}]: "
read -r NS_DOMAIN
NS_DOMAIN="${NS_DOMAIN:-ns.${DOMAIN}}"

# ─── Confirm ──────────────────────────────────────────────
echo ""
echo -e "  ${BOLD}Installation Plan${NC}"
echo -e "  ┌─────────────────────────────────────────┐"
echo -e "  │  Domain    : ${GREEN}${DOMAIN}${NC}"
echo -e "  │  NS Domain : ${GREEN}${NS_DOMAIN}${NC}"
echo -e "  │  OS        : $OS_ID $OS_VER"
echo -e "  │"
echo -e "  │  ${CYAN}✓${NC} SSH (22) + Dropbear (109)"
echo -e "  │  ${CYAN}✓${NC} SSH WS/TLS (443) + NonTLS (8880)"
echo -e "  │  ${CYAN}✓${NC} SSH UDP 1-65535 (badvpn :7300)"
echo -e "  │  ${CYAN}✓${NC} VMess/VLess/Trojan/SS WS (443)"
echo -e "  │  ${CYAN}✓${NC} VMess/VLess/Trojan/SS gRPC (443)"
echo -e "  │  ${CYAN}✓${NC} VMess/VLess NonTLS WS (80)"
echo -e "  │  ${CYAN}✓${NC} OpenVPN SSL/TCP (1194)"
echo -e "  │  ${CYAN}✓${NC} SlowDNS UDP (5300)"
echo -e "  │  ${CYAN}✓${NC} NoobzVPN (8081)"
echo -e "  │  ${CYAN}✓${NC} Squid HTTP Proxy (3128)"
echo -e "  └─────────────────────────────────────────┘"
echo ""
echo -ne "  ${YELLOW}[?]${NC} Proceed? [Y/n]: "
read -r CONFIRM
[[ "${CONFIRM,,}" == "n" ]] && { echo "Aborted."; exit 0; }
echo ""

# helper: retry download
download() {
    local url="$1" dest="$2"
    for i in 1 2 3; do
        wget -qO "$dest" "$url" && return 0
        warn "Download attempt $i failed: $url"
        sleep 2
    done
    return 1
}


install_rust_cargo() {
    if command -v cargo >/dev/null 2>&1 && command -v rustc >/dev/null 2>&1; then
        info "Rust/Cargo ready: $(cargo --version)"
        return 0
    fi

    info "Installing Rust toolchain + Cargo..."
    export RUSTUP_HOME="${RUSTUP_HOME:-/root/.rustup}"
    export CARGO_HOME="${CARGO_HOME:-/root/.cargo}"
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --default-toolchain stable --no-modify-path
    export PATH="$CARGO_HOME/bin:$PATH"
    cat > /etc/profile.d/katsu-rust.sh <<'EOF'
export CARGO_HOME="${CARGO_HOME:-/root/.cargo}"
export PATH="$CARGO_HOME/bin:$PATH"
EOF
    command -v cargo >/dev/null 2>&1 || error "Cargo installation failed"
    command -v rustc >/dev/null 2>&1 || error "Rustc installation failed"
    info "Rust/Cargo installed: $(cargo --version)"
}

run_katsu_verify() {
    local src_dir="$1"
    if [[ -x "$src_dir/scripts/verify.sh" ]]; then
        (cd "$src_dir" && bash scripts/verify.sh) || error "Project verification failed. Fix compile errors above before production install."
    else
        (cd "$src_dir" && cargo fmt --check && cargo check && cargo build --release) \
            || error "Project verification failed."
    fi
}

# ══════════════════════════════════════════════════════════
# STEP 1: System packages
# ══════════════════════════════════════════════════════════
step 1 "Installing system packages"

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq

# Core packages — semua yang dibutuhkan
apt-get install -y --no-install-recommends \
    curl wget unzip tar git socat ufw netfilter-persistent \
    nginx \
    certbot python3-certbot-nginx \
    dropbear \
    openvpn \
    stunnel4 \
    squid \
    vnstat net-tools iproute2 \
    jq uuid-runtime sqlite3 \
    ca-certificates gnupg lsb-release \
    iptables \
    build-essential cmake pkg-config openssl rsync \
    libssl-dev \
    2>/dev/null

# ── badvpn: build dari source (paling reliable) ────────────
if ! command -v badvpn-udpgw &>/dev/null; then
    info "Building badvpn-udpgw from source..."
    apt-get install -y --no-install-recommends cmake libssl-dev 2>/dev/null
    cd /tmp
    rm -rf badvpn
    git clone --depth=1 https://github.com/ambrop72/badvpn.git badvpn 2>/dev/null \
        || { warn "badvpn git clone failed — trying apt"; apt-get install -y badvpn 2>/dev/null || true; }

    if [[ -d /tmp/badvpn ]]; then
        mkdir -p /tmp/badvpn/build && cd /tmp/badvpn/build
        cmake .. -DBUILD_NOTHING_BY_DEFAULT=1 -DBUILD_UDPGW=1 \
            -DCMAKE_BUILD_TYPE=Release 2>/dev/null
        make -j"$(nproc)" 2>/dev/null
        install -m 755 udpgw/badvpn-udpgw /usr/local/bin/badvpn-udpgw
        cd / && rm -rf /tmp/badvpn
        info "badvpn-udpgw built: $(which badvpn-udpgw)"
    fi
fi

# ── dnstt (SlowDNS server) ─────────────────────────────────
if ! command -v dnstt-server &>/dev/null; then
    info "Installing dnstt-server (SlowDNS)..."
    DNSTT_URL="https://www.bamsoftware.com/software/dnstt/dnstt-20220208.zip"
    if download "$DNSTT_URL" /tmp/dnstt.zip; then
        unzip -qo /tmp/dnstt.zip -d /tmp/dnstt_src
        # Build from source — requires Go
        if ! command -v go &>/dev/null; then
            GO_URL="https://go.dev/dl/go1.21.6.linux-amd64.tar.gz"
            download "$GO_URL" /tmp/go.tar.gz
            tar -C /usr/local -xzf /tmp/go.tar.gz
            export PATH="/usr/local/go/bin:$PATH"
            echo 'export PATH="/usr/local/go/bin:$PATH"' >> /etc/profile.d/go.sh
            rm -f /tmp/go.tar.gz
        fi
        cd /tmp/dnstt_src/dnstt-*/
        go build -o /usr/local/bin/dnstt-server ./cmd/dnstt-server/ 2>/dev/null \
            && info "dnstt-server built successfully" \
            || warn "dnstt build failed — SlowDNS will be disabled"
        cd / && rm -rf /tmp/dnstt.zip /tmp/dnstt_src
    else
        warn "dnstt download failed — SlowDNS disabled"
    fi
fi

info "All packages installed"

# ══════════════════════════════════════════════════════════
# STEP 2: Rust/Cargo toolchain
# ══════════════════════════════════════════════════════════
step 2 "Installing Rust/Cargo build toolchain"
install_rust_cargo

# ══════════════════════════════════════════════════════════
# STEP 3: Xray-core
# ══════════════════════════════════════════════════════════
step 3 "Installing Xray-core v${XRAY_VERSION}"

mkdir -p /usr/local/bin /usr/local/share/xray "$XRAY_DIR/json"

XRAY_URL="https://github.com/XTLS/Xray-core/releases/download/v${XRAY_VERSION}/Xray-linux-64.zip"
download "$XRAY_URL" /tmp/xray.zip || error "Cannot download Xray"
unzip -qo /tmp/xray.zip -d /tmp/xray_ext
install -m 755 /tmp/xray_ext/xray /usr/local/bin/xray
# Xray geodata
install -m 644 /tmp/xray_ext/geoip.dat   /usr/local/share/xray/geoip.dat   2>/dev/null || true
install -m 644 /tmp/xray_ext/geosite.dat /usr/local/share/xray/geosite.dat 2>/dev/null || true
rm -rf /tmp/xray.zip /tmp/xray_ext

info "Xray $(xray version 2>/dev/null | head -1 | awk '{print $2}') installed"

# ══════════════════════════════════════════════════════════
# STEP 4: Xray configs
# ══════════════════════════════════════════════════════════
step 4 "Generating Xray configs"

mkdir -p "$XRAY_DIR/json"

# ── WS (port 10001-10004, behind Nginx) ───────────────────
cat > "$XRAY_DIR/json/ws.json" << 'EOF'
{
  "log": {"loglevel": "warning"},
  "inbounds": [
    {
      "tag": "vmess-ws", "port": 10001, "listen": "127.0.0.1",
      "protocol": "vmess",
      "settings": {"clients": [], "disableInsecureEncryption": true},
      "streamSettings": {"network": "ws", "security": "none", "wsSettings": {"path": "/vmess-ws"}},
      "sniffing": {"enabled": true, "destOverride": ["http","tls"]}
    },
    {
      "tag": "vless-ws", "port": 10002, "listen": "127.0.0.1",
      "protocol": "vless",
      "settings": {"clients": [], "decryption": "none"},
      "streamSettings": {"network": "ws", "security": "none", "wsSettings": {"path": "/vless-ws"}}
    },
    {
      "tag": "trojan-ws", "port": 10003, "listen": "127.0.0.1",
      "protocol": "trojan",
      "settings": {"clients": []},
      "streamSettings": {"network": "ws", "security": "none", "wsSettings": {"path": "/trojan-ws"}}
    },
    {
      "tag": "ss-ws", "port": 10004, "listen": "127.0.0.1",
      "protocol": "shadowsocks",
      "settings": {"clients": [], "method": "aes-256-gcm", "network": "tcp,udp"},
      "streamSettings": {"network": "ws", "security": "none", "wsSettings": {"path": "/ss-ws"}}
    }
  ],
  "outbounds": [
    {"protocol": "freedom"},
    {"protocol": "blackhole", "tag": "blocked"}
  ],
  "routing": {
    "rules": [{"type": "field", "ip": ["geoip:private"], "outboundTag": "blocked"}]
  }
}
EOF

# ── gRPC (port 10011-10014, behind Nginx) ─────────────────
cat > "$XRAY_DIR/json/grpc.json" << 'EOF'
{
  "log": {"loglevel": "warning"},
  "inbounds": [
    {
      "tag": "vmess-grpc", "port": 10011, "listen": "127.0.0.1",
      "protocol": "vmess",
      "settings": {"clients": [], "disableInsecureEncryption": true},
      "streamSettings": {"network": "grpc", "security": "none", "grpcSettings": {"serviceName": "vmess-grpc"}}
    },
    {
      "tag": "vless-grpc", "port": 10012, "listen": "127.0.0.1",
      "protocol": "vless",
      "settings": {"clients": [], "decryption": "none"},
      "streamSettings": {"network": "grpc", "security": "none", "grpcSettings": {"serviceName": "vless-grpc"}}
    },
    {
      "tag": "trojan-grpc", "port": 10013, "listen": "127.0.0.1",
      "protocol": "trojan",
      "settings": {"clients": []},
      "streamSettings": {"network": "grpc", "security": "none", "grpcSettings": {"serviceName": "trojan-grpc"}}
    },
    {
      "tag": "ss-grpc", "port": 10014, "listen": "127.0.0.1",
      "protocol": "shadowsocks",
      "settings": {"clients": [], "method": "aes-256-gcm", "network": "tcp,udp"},
      "streamSettings": {"network": "grpc", "security": "none", "grpcSettings": {"serviceName": "ss-grpc"}}
    }
  ],
  "outbounds": [{"protocol": "freedom"}]
}
EOF

# ── NonTLS WS (port 10021-10022, behind Nginx port 80) ────
cat > "$XRAY_DIR/json/nontls.json" << 'EOF'
{
  "log": {"loglevel": "warning"},
  "inbounds": [
    {
      "tag": "vmess-nontls", "port": 10021, "listen": "127.0.0.1",
      "protocol": "vmess",
      "settings": {"clients": []},
      "streamSettings": {"network": "ws", "security": "none", "wsSettings": {"path": "/vmess-nontls"}}
    },
    {
      "tag": "vless-nontls", "port": 10022, "listen": "127.0.0.1",
      "protocol": "vless",
      "settings": {"clients": [], "decryption": "none"},
      "streamSettings": {"network": "ws", "security": "none", "wsSettings": {"path": "/vless-nontls"}}
    }
  ],
  "outbounds": [{"protocol": "freedom"}]
}
EOF

echo "$DOMAIN" > "$XRAY_DIR/domain"
info "Xray configs: ws / grpc / nontls"

# ══════════════════════════════════════════════════════════
# STEP 5: SSH + Dropbear + UDP gateway
# ══════════════════════════════════════════════════════════
step 5 "Configuring SSH, Dropbear, UDP gateway"

# ── OpenSSH ───────────────────────────────────────────────
sed -i 's/^#*Port .*/Port 22/'                                    /etc/ssh/sshd_config
sed -i 's/^#*PasswordAuthentication.*/PasswordAuthentication yes/' /etc/ssh/sshd_config
sed -i 's/^#*GatewayPorts.*/GatewayPorts yes/'                    /etc/ssh/sshd_config
systemctl restart ssh 2>/dev/null || systemctl restart sshd 2>/dev/null || true
systemctl enable  ssh 2>/dev/null || systemctl enable  sshd 2>/dev/null || true
info "OpenSSH: port 22"

# ── Dropbear ──────────────────────────────────────────────
# Hapus config lama supaya tidak bentrok
cat > /etc/default/dropbear << 'EOF'
NO_START=0
DROPBEAR_PORT=109
DROPBEAR_EXTRA_ARGS="-w -s"
DROPBEAR_BANNER=""
EOF
# Ubuntu 22.04 pakainya dropbear-run
DROPBEAR_SVC="dropbear"
systemctl is-active dropbear-run &>/dev/null && DROPBEAR_SVC="dropbear-run"
systemctl restart "$DROPBEAR_SVC" 2>/dev/null && systemctl enable "$DROPBEAR_SVC" 2>/dev/null || true
info "Dropbear: port 109"

# ── UDP Gateway (badvpn) ───────────────────────────────────
UDPGW_BIN=""
command -v badvpn-udpgw        &>/dev/null && UDPGW_BIN="badvpn-udpgw"
command -v /usr/local/bin/badvpn-udpgw &>/dev/null && UDPGW_BIN="/usr/local/bin/badvpn-udpgw"

if [[ -n "$UDPGW_BIN" ]]; then
    cat > /etc/systemd/system/udpgw.service << EOF
[Unit]
Description=BadVPN UDP Gateway
After=network.target

[Service]
Type=simple
ExecStart=${UDPGW_BIN} --listen-addr 127.0.0.1:7300 --max-clients 500 --max-connections-for-client 10
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF
    systemctl daemon-reload
    systemctl enable --now udpgw
    info "UDP gateway (badvpn): port 7300"
else
    warn "badvpn-udpgw not found — SSH UDP will not work"
fi

# ── SSH WebSocket relay (port 2082 → Nginx 8880) ──────────
cat > /etc/systemd/system/ssh-ws.service << 'EOF'
[Unit]
Description=SSH WebSocket Proxy (Non-TLS)
After=network.target

[Service]
Type=simple
ExecStart=/usr/bin/socat TCP-LISTEN:2082,reuseaddr,fork TCP:127.0.0.1:22
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF
# Note: SSH WS/TLS port 443 dilayani langsung oleh katsu-tunnel /ws handler
systemctl daemon-reload
systemctl enable --now ssh-ws 2>/dev/null || true
info "SSH NonTLS WS relay: port 2082"

# ══════════════════════════════════════════════════════════
# STEP 6: OpenVPN SSL/TCP
# ══════════════════════════════════════════════════════════
step 6 "Configuring OpenVPN + Stunnel"

mkdir -p /etc/openvpn /var/log/openvpn

# Detect nogroup / nobody
OVPN_GROUP="nogroup"
getent group nogroup &>/dev/null || OVPN_GROUP="nobody"

# Generate certs
if [[ ! -f /etc/openvpn/server.crt ]]; then
    info "Generating OpenVPN certificates..."
    openssl req -x509 -nodes -days 3650 -newkey rsa:2048 \
        -keyout /etc/openvpn/server.key \
        -out    /etc/openvpn/server.crt \
        -subj   "/CN=${DOMAIN}" 2>/dev/null
    info "Generating DH params (this takes ~30 seconds)..."
    openssl dhparam -out /etc/openvpn/dh.pem 2048 2>/dev/null
fi

cat > /etc/openvpn/server.conf << EOF
port 1194
proto tcp
dev tun
ca   /etc/openvpn/server.crt
cert /etc/openvpn/server.crt
key  /etc/openvpn/server.key
dh   /etc/openvpn/dh.pem
server 10.8.0.0 255.255.255.0
ifconfig-pool-persist /var/log/openvpn/ipp.txt
push "redirect-gateway def1 bypass-dhcp"
push "dhcp-option DNS 1.1.1.1"
push "dhcp-option DNS 8.8.8.8"
keepalive 10 120
cipher AES-256-CBC
persist-key
persist-tun
user  nobody
group ${OVPN_GROUP}
status /var/log/openvpn/status.log
verb 3
EOF

# IP forwarding
echo 'net.ipv4.ip_forward=1' > /etc/sysctl.d/99-katsu.conf
sysctl -p /etc/sysctl.d/99-katsu.conf >/dev/null 2>&1

# NAT rule
VPN_IFACE=$(ip -4 route show default | awk '{print $5}' | head -1)
iptables -t nat -A POSTROUTING -s 10.8.0.0/24 -o "$VPN_IFACE" -j MASQUERADE 2>/dev/null || true
# Persist iptables
mkdir -p /etc/iptables
netfilter-persistent save 2>/dev/null || iptables-save > /etc/iptables/rules.v4 2>/dev/null || true

systemctl enable --now openvpn@server 2>/dev/null \
    && info "OpenVPN: port 1194 TCP" \
    || warn "OpenVPN failed to start — check: journalctl -u openvpn@server"

# ── Stunnel — OVPN over SSL (wraps port 1194 → accessible via 443) ──
mkdir -p /etc/stunnel

# Generate stunnel cert
if [[ ! -f /etc/stunnel/stunnel.pem ]]; then
    openssl req -x509 -nodes -days 3650 -newkey rsa:2048 \
        -keyout /etc/stunnel/stunnel.pem \
        -out    /etc/stunnel/stunnel.pem \
        -subj   "/CN=${DOMAIN}" 2>/dev/null
    chmod 600 /etc/stunnel/stunnel.pem
fi

cat > /etc/stunnel/stunnel.conf << EOF
pid = /run/stunnel4/stunnel.pid
setuid = stunnel4
setgid = stunnel4
output = /var/log/stunnel4/stunnel.log

[openvpn-ssl]
accept  = 0.0.0.0:992
connect = 127.0.0.1:1194
cert    = /etc/stunnel/stunnel.pem
EOF

# Enable stunnel autostart
sed -i 's/^ENABLED=.*/ENABLED=1/' /etc/default/stunnel4 2>/dev/null || echo "ENABLED=1" >> /etc/default/stunnel4

mkdir -p /var/log/stunnel4
systemctl enable --now stunnel4 2>/dev/null \
    && info "Stunnel: OVPN SSL port 992" \
    || warn "Stunnel failed — check /etc/stunnel/stunnel.conf"

# ── Generate client OVPN config template ──────────────────
cat > /etc/openvpn/client.ovpn << EOF
client
dev tun
proto tcp
remote ${DOMAIN} 1194
resolv-retry infinite
nobind
persist-key
persist-tun
cipher AES-256-CBC
verb 3
<ca>
$(cat /etc/openvpn/server.crt)
</ca>
EOF
info "Client config template: /etc/openvpn/client.ovpn"

# ══════════════════════════════════════════════════════════
# STEP 7: SlowDNS
# ══════════════════════════════════════════════════════════
step 7 "Configuring SlowDNS (port 5300)"

mkdir -p "$SLOWDNS_DIR"

# Generate keypair
if [[ ! -f "$SLOWDNS_DIR/server.key" ]]; then
    if command -v dnstt-server &>/dev/null; then
        dnstt-server -gen-key \
            -privkey-file "$SLOWDNS_DIR/server.key" \
            -pubkey-file  "$SLOWDNS_DIR/server.pub" 2>/dev/null \
            && info "SlowDNS keypair generated" \
            || {
                # fallback keygen
                openssl genpkey -algorithm ed25519 -out "$SLOWDNS_DIR/server.key.pem" 2>/dev/null
                openssl pkey -in "$SLOWDNS_DIR/server.key.pem" -pubout -out "$SLOWDNS_DIR/server.pub.pem" 2>/dev/null
                openssl rand -hex 32 > "$SLOWDNS_DIR/server.key"
                openssl rand -hex 32 > "$SLOWDNS_DIR/server.pub"
                warn "Used fallback key generation"
            }
    else
        # dnstt not available — generate placeholder
        openssl rand -hex 32 > "$SLOWDNS_DIR/server.key"
        openssl rand -hex 32 > "$SLOWDNS_DIR/server.pub"
        warn "dnstt not installed — SlowDNS disabled (keys saved for later)"
    fi
fi

echo "$NS_DOMAIN" > "$SLOWDNS_DIR/nsdomain"

if command -v dnstt-server &>/dev/null; then
    cat > /etc/systemd/system/slowdns.service << EOF
[Unit]
Description=SlowDNS Server (dnstt)
After=network.target

[Service]
Type=simple
ExecStart=/usr/local/bin/dnstt-server -udp :5300 -privkey-file ${SLOWDNS_DIR}/server.key ${NS_DOMAIN}
Restart=always
RestartSec=5
StandardOutput=journal
StandardError=journal

[Install]
WantedBy=multi-user.target
EOF
    systemctl daemon-reload
    systemctl enable --now slowdns 2>/dev/null \
        && info "SlowDNS: UDP port 5300 | NS: $NS_DOMAIN" \
        || warn "SlowDNS failed to start"
else
    warn "SlowDNS skipped — install dnstt-server manually later"
fi

# ══════════════════════════════════════════════════════════
# STEP 8: SSL Certificate + Nginx
# ══════════════════════════════════════════════════════════
step 8 "SSL Certificate + Nginx"

systemctl stop nginx 2>/dev/null || true
sleep 1

# ── SSL cert ──────────────────────────────────────────────
SSL_CERT="" SSL_KEY=""
if certbot certonly --standalone \
        -d "$DOMAIN" \
        --non-interactive --agree-tos \
        --email "admin@${DOMAIN}" \
        --no-eff-email 2>/dev/null; then
    SSL_CERT="/etc/letsencrypt/live/$DOMAIN/fullchain.pem"
    SSL_KEY="/etc/letsencrypt/live/$DOMAIN/privkey.pem"
    # Auto-renew
    (crontab -l 2>/dev/null; echo "0 3 * * * certbot renew --quiet && systemctl reload nginx") \
        | sort -u | crontab -
    info "Let's Encrypt SSL obtained"
else
    warn "Let's Encrypt failed — generating self-signed cert"
    mkdir -p "$CONFIG_DIR/ssl"
    openssl req -x509 -nodes -days 3650 -newkey rsa:2048 \
        -keyout "$CONFIG_DIR/ssl/key.pem" \
        -out    "$CONFIG_DIR/ssl/cert.pem" \
        -subj   "/CN=$DOMAIN" 2>/dev/null
    SSL_CERT="$CONFIG_DIR/ssl/cert.pem"
    SSL_KEY="$CONFIG_DIR/ssl/key.pem"
    warn "Self-signed used — run 'certbot certonly -d $DOMAIN' after DNS points to this VPS"
fi

# ── Nginx config ──────────────────────────────────────────
rm -f /etc/nginx/sites-enabled/default /etc/nginx/conf.d/default.conf 2>/dev/null || true

cat > /etc/nginx/conf.d/katsu-tunnel.conf << NGINX_EOF
# ── Port 80 : NonTLS + redirect ───────────────────────────
server {
    listen 80;
    server_name ${DOMAIN};

    location /vmess-nontls {
        proxy_pass         http://127.0.0.1:10021;
        proxy_http_version 1.1;
        proxy_set_header   Upgrade \$http_upgrade;
        proxy_set_header   Connection "upgrade";
        proxy_set_header   Host \$host;
        proxy_read_timeout 3600s;
    }
    location /vless-nontls {
        proxy_pass         http://127.0.0.1:10022;
        proxy_http_version 1.1;
        proxy_set_header   Upgrade \$http_upgrade;
        proxy_set_header   Connection "upgrade";
        proxy_set_header   Host \$host;
        proxy_read_timeout 3600s;
    }
    location / { return 301 https://\$host\$request_uri; }
}

# ── Port 8880 : SSH NonTLS WebSocket ──────────────────────
server {
    listen 8880;
    server_name ${DOMAIN};
    location / {
        proxy_pass         http://127.0.0.1:2082;
        proxy_http_version 1.1;
        proxy_set_header   Upgrade \$http_upgrade;
        proxy_set_header   Connection "upgrade";
        proxy_set_header   Host \$host;
        proxy_set_header   X-Real-IP \$remote_addr;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }
}

# ── Port 443 : TLS (semua protokol) ───────────────────────
server {
    listen 443 ssl http2;
    server_name ${DOMAIN};

    ssl_certificate     ${SSL_CERT};
    ssl_certificate_key ${SSL_KEY};
    ssl_protocols       TLSv1.2 TLSv1.3;
    ssl_ciphers         ECDHE-ECDSA-AES256-GCM-SHA384:ECDHE-RSA-AES256-GCM-SHA384:ECDHE-ECDSA-CHACHA20-POLY1305;
    ssl_prefer_server_ciphers on;
    ssl_session_cache   shared:SSL:20m;
    ssl_session_timeout 1d;

    # Dashboard & REST API
    location / {
        proxy_pass         http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header   Host \$host;
        proxy_set_header   X-Real-IP \$remote_addr;
        proxy_set_header   X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header   X-Forwarded-Proto https;
        proxy_read_timeout 60s;
    }

    # SSH WS/TLS
    location /ssh-ws {
        proxy_pass         http://127.0.0.1:8080/ws;
        proxy_http_version 1.1;
        proxy_set_header   Upgrade \$http_upgrade;
        proxy_set_header   Connection "upgrade";
        proxy_set_header   Host \$host;
        proxy_set_header   X-Real-IP \$remote_addr;
        proxy_read_timeout 3600s;
        proxy_send_timeout 3600s;
    }

    # VMess WS
    location /vmess-ws {
        proxy_pass http://127.0.0.1:10001;
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host \$host;
        proxy_read_timeout 3600s;
    }
    # VLess WS
    location /vless-ws {
        proxy_pass http://127.0.0.1:10002;
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host \$host;
        proxy_read_timeout 3600s;
    }
    # Trojan WS
    location /trojan-ws {
        proxy_pass http://127.0.0.1:10003;
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host \$host;
        proxy_read_timeout 3600s;
    }
    # Shadowsocks WS
    location /ss-ws {
        proxy_pass http://127.0.0.1:10004;
        proxy_http_version 1.1;
        proxy_set_header Upgrade \$http_upgrade;
        proxy_set_header Connection "upgrade";
        proxy_set_header Host \$host;
        proxy_read_timeout 3600s;
    }

    # VMess gRPC
    location /vmess-grpc {
        grpc_pass grpc://127.0.0.1:10011;
        grpc_set_header Host \$host;
        grpc_read_timeout 3600s;
        grpc_send_timeout 3600s;
    }
    # VLess gRPC
    location /vless-grpc {
        grpc_pass grpc://127.0.0.1:10012;
        grpc_set_header Host \$host;
        grpc_read_timeout 3600s;
        grpc_send_timeout 3600s;
    }
    # Trojan gRPC
    location /trojan-grpc {
        grpc_pass grpc://127.0.0.1:10013;
        grpc_set_header Host \$host;
        grpc_read_timeout 3600s;
        grpc_send_timeout 3600s;
    }
    # Shadowsocks gRPC
    location /ss-grpc {
        grpc_pass grpc://127.0.0.1:10014;
        grpc_set_header Host \$host;
        grpc_read_timeout 3600s;
        grpc_send_timeout 3600s;
    }
}
NGINX_EOF

nginx -t 2>/dev/null || error "Nginx config invalid — check /etc/nginx/conf.d/katsu-tunnel.conf"
systemctl start nginx && systemctl enable nginx
info "Nginx ready: port 80 / 443 / 8880"

# ══════════════════════════════════════════════════════════
# STEP 9: KatsuTunnel binary + config
# ══════════════════════════════════════════════════════════
step 9 "Installing KatsuTunnel management system"

mkdir -p "$INSTALL_DIR" "$CONFIG_DIR" "$DATA_DIR"

BINARY_URL="https://github.com/${GITHUB_REPO}/releases/latest/download/katsu-tunnel-linux-amd64"
if [[ -x "./target/release/katsu-tunnel" ]]; then
    install -m 755 ./target/release/katsu-tunnel /usr/local/bin/katsu-tunnel
    info "Installed local target/release/katsu-tunnel"
elif [[ -x "./katsu-tunnel-linux-amd64" ]]; then
    install -m 755 ./katsu-tunnel-linux-amd64 /usr/local/bin/katsu-tunnel
    info "Installed local katsu-tunnel-linux-amd64"
elif download "$BINARY_URL" /usr/local/bin/katsu-tunnel; then
    chmod +x /usr/local/bin/katsu-tunnel
    info "Binary downloaded from ${GITHUB_REPO} release"
else
    warn "Binary not in Releases — building from source"
    install_rust_cargo
    if [[ -f ./Cargo.toml ]]; then
        SRC_DIR="$PWD"
    else
        TARBALL="https://github.com/${GITHUB_REPO}/archive/refs/heads/${BRANCH:-main}.tar.gz"
        download "$TARBALL" /tmp/katsu-src.tar.gz || error "Source download failed. Set GITHUB_REPO=owner/repo or run this installer from the source directory."
        rm -rf /tmp/katsu-src
        mkdir -p /tmp/katsu-src
        tar -xzf /tmp/katsu-src.tar.gz -C /tmp/katsu-src --strip-components=1
        SRC_DIR="/tmp/katsu-src"
    fi
    run_katsu_verify "$SRC_DIR"
    rm -rf "$INSTALL_DIR"
    mkdir -p "$INSTALL_DIR"
    rsync -a --delete --exclude target "$SRC_DIR"/ "$INSTALL_DIR"/ 2>/dev/null || cp -a "$SRC_DIR"/. "$INSTALL_DIR"/
    install -m 755 "${SRC_DIR}/target/release/katsu-tunnel" /usr/local/bin/katsu-tunnel
    rm -rf /tmp/katsu-src.tar.gz /tmp/katsu-src
    cd /
    info "Binary built from source and source copied to $INSTALL_DIR"
fi

# ── Generate secrets ──────────────────────────────────────
JWT_SECRET=$(openssl rand -hex 32)
MASTER_TOKEN=$(openssl rand -hex 32)

cat > "$CONFIG_DIR/config.toml" << TOML_EOF
listen_addr = "127.0.0.1"
listen_port = 8080
domain = "${DOMAIN}"
server_name = "KatsuTunnel v1.0"
database_url = "sqlite:///var/lib/katsu-tunnel/db.sqlite3?mode=rwc"
jwt_secret = "${JWT_SECRET}"
api_master_token = "${MASTER_TOKEN}"
telegram_token = ""
telegram_chat_id = ""

ssh_port = 22
dropbear_port = 109
ssh_ws_port = 2082
ovpn_port = 1194

xray_ws_port = 443
xray_grpc_port = 443
xray_upgrade_port = 443
xray_xhttp_port = 443

ss_port = 8388
ss_method = "aes-256-gcm"

noobzvpn_port = 8081
udpzivpn_port = 7300
slowdns_port = 5300
squid_port = 3128

xray_config_dir = "/etc/xray"
xray_binary = "/usr/local/bin/xray"
quota_lock_action = "lock"
expire_check_interval_secs = 60
session_cleanup_secs = 120
bw_flush_interval_secs = 10
webhook_retry_attempts = 3
webhook_retry_delay_secs = 5
TOML_EOF

# ── DB migrate + seed master token ────────────────────────
katsu-tunnel migrate --config "$CONFIG_DIR/config.toml" 2>/dev/null \
    && info "Database initialized" \
    || warn "Migration warning — check binary"

TOKEN_HASH=$(printf '%s' "$MASTER_TOKEN" | sha256sum | awk '{print $1}')
sqlite3 "$DATA_DIR/db.sqlite3" \
    "INSERT OR IGNORE INTO api_tokens(name,token_hash,role) VALUES('admin','${TOKEN_HASH}','admin');" \
    2>/dev/null || true

info "Config: $CONFIG_DIR/config.toml"

# ══════════════════════════════════════════════════════════
# STEP 10: Systemd services + Firewall
# ══════════════════════════════════════════════════════════
step 10 "Enabling services + firewall"

# ── katsu-tunnel.service ──────────────────────────────────
cat > /etc/systemd/system/katsu-tunnel.service << 'SYSD'
[Unit]
Description=KatsuTunnel VPN Management
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=root
WorkingDirectory=/opt/katsu-tunnel
ExecStart=/usr/local/bin/katsu-tunnel serve --config /etc/katsu-tunnel/config.toml
Restart=always
RestartSec=5
LimitNOFILE=1048576
Environment="RUST_LOG=katsu_tunnel=info"

[Install]
WantedBy=multi-user.target
SYSD

# ── xray@.service template ────────────────────────────────
cat > /etc/systemd/system/xray@.service << 'SYSD'
[Unit]
Description=Xray (%i)
After=network-online.target

[Service]
Type=simple
User=root
ExecStart=/usr/local/bin/xray run -config /etc/xray/json/%i.json
Restart=on-failure
RestartSec=3
LimitNOFILE=1048576

[Install]
WantedBy=multi-user.target
SYSD

systemctl daemon-reload

# ── Start & enable semua services ─────────────────────────
declare -A SVCS=(
    ["xray@ws"]="Xray WebSocket (VMess/VLess/Trojan/SS)"
    ["xray@grpc"]="Xray gRPC (VMess/VLess/Trojan/SS)"
    ["xray@nontls"]="Xray NonTLS (VMess/VLess port 80)"
    ["katsu-tunnel"]="KatsuTunnel Management"
)

for svc in "${!SVCS[@]}"; do
    systemctl enable "$svc" 2>/dev/null
    systemctl restart "$svc" 2>/dev/null \
        && ok "${SVCS[$svc]}" \
        || warn "${SVCS[$svc]} — FAILED (journalctl -u $svc -n 20)"
done

# ── Firewall ──────────────────────────────────────────────
if command -v ufw &>/dev/null; then
    ufw --force reset      2>/dev/null
    ufw default deny incoming 2>/dev/null
    ufw default allow outgoing 2>/dev/null
    for port in 22 80 443 109 992 1194 8388 8081 7300 3128 8880 5300; do
        ufw allow "$port" 2>/dev/null
    done
    ufw --force enable 2>/dev/null
    info "UFW: all required ports opened"
fi

# ── Save install info ─────────────────────────────────────
mkdir -p /root/.katsu
SLOWDNS_PUB=$(cat "${SLOWDNS_DIR}/server.pub" 2>/dev/null || echo "N/A")
cat > /root/.katsu/info << EOF
DOMAIN=${DOMAIN}
NS_DOMAIN=${NS_DOMAIN}
MASTER_TOKEN=${MASTER_TOKEN}
SLOWDNS_PUBKEY=${SLOWDNS_PUB}
SSL_CERT=${SSL_CERT}
INSTALLED_AT=$(date '+%Y-%m-%d %H:%M:%S')
EOF
chmod 600 /root/.katsu/info

# ══════════════════════════════════════════════════════════
# SELESAI!
# ══════════════════════════════════════════════════════════
SLOWDNS_PUB=$(cat "${SLOWDNS_DIR}/server.pub" 2>/dev/null || echo "N/A")

clear
echo -e "${GREEN}${BOLD}"
echo "  ╔══════════════════════════════════════════════════════╗"
echo "  ║                                                      ║"
echo "  ║    ⚡  KatsuTunnel Installation Complete!  ⚡       ║"
echo "  ║                                                      ║"
echo "  ╚══════════════════════════════════════════════════════╝"
echo -e "${NC}"
echo ""
echo -e "  ${BOLD}🌐 Dashboard${NC}  : ${CYAN}https://${DOMAIN}/dashboard${NC}"
echo -e "  ${BOLD}🔑 API Token${NC}  : ${YELLOW}${MASTER_TOKEN}${NC}"
echo -e "  ${BOLD}📂 Config${NC}     : ${CONFIG_DIR}/config.toml"
echo -e "  ${BOLD}💾 Database${NC}   : ${DATA_DIR}/db.sqlite3"
echo ""
echo -e "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo -e "  ${BOLD}${CYAN}Protocol              Port    Transport${NC}"
echo -e "  ──────────────────────────────────────────────────"
echo -e "  SSH OpenSSH           22      TCP"
echo -e "  SSH Dropbear          109     TCP"
echo -e "  SSH WS / TLS          443     WS  →  /ssh-ws"
echo -e "  SSH NonTLS            8880    WS  plain"
echo -e "  SSH UDP               1-65535 UDP via udpgw :7300"
echo -e "  ──────────────────────────────────────────────────"
echo -e "  VMess WS TLS          443     WS  →  /vmess-ws"
echo -e "  VMess gRPC TLS        443     gRPC → /vmess-grpc"
echo -e "  VMess NonTLS          80      WS  →  /vmess-nontls"
echo -e "  VLess WS TLS          443     WS  →  /vless-ws"
echo -e "  VLess gRPC TLS        443     gRPC → /vless-grpc"
echo -e "  VLess NonTLS          80      WS  →  /vless-nontls"
echo -e "  Trojan WS TLS         443     WS  →  /trojan-ws"
echo -e "  Trojan gRPC TLS       443     gRPC → /trojan-grpc"
echo -e "  Shadowsocks WS TLS    443     WS  →  /ss-ws"
echo -e "  Shadowsocks gRPC TLS  443     gRPC → /ss-grpc"
echo -e "  ──────────────────────────────────────────────────"
echo -e "  OpenVPN SSL/TCP       1194    TCP"
echo -e "  OpenVPN over Stunnel  992     SSL wrap"
echo -e "  SlowDNS               5300    UDP"
echo -e "  NoobzVPN              8081    TCP"
echo -e "  UDP Gateway           7300    badvpn"
echo -e "  Squid Proxy           3128    HTTP"
echo -e "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""
echo -e "  ${BOLD}🐌 SlowDNS:${NC}"
echo -e "     NS Domain  : ${CYAN}${NS_DOMAIN}${NC}"
echo -e "     Public Key : ${YELLOW}${SLOWDNS_PUB}${NC}"
echo ""
echo -e "  ${BOLD}🤖 Telegram Bot:${NC} edit ${CONFIG_DIR}/config.toml"
echo -e "     Set telegram_token + telegram_chat_id"
echo -e "     Lalu: systemctl restart katsu-tunnel"
echo ""
echo -e "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo -e "  ${YELLOW}⚠️  Token & info tersimpan di: /root/.katsu/info${NC}"
echo -e "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━"
echo ""
