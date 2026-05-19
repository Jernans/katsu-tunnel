# KatsuTunnel Final One-Click Install

Repository target: `Jernans/katsu-tunnel`

## One-click install

Upload all files in this package to GitHub repository `Jernans/katsu-tunnel`, branch `main`, then run on a fresh Ubuntu 22.04 or Debian 11 VPS:

```bash
bash <(curl -sSL https://raw.githubusercontent.com/Jernans/katsu-tunnel/main/install-ready.sh)
```

The installer will ask for:

1. Main domain, for example `vpn.example.com`
2. SlowDNS NS domain, default `ns.<main-domain>`
3. Confirmation before changing the server

## What the installer does

- Installs system packages, Nginx, Certbot, SQLite, Xray, OpenVPN, Dropbear, Squid, UFW, Rust/Cargo.
- Builds `katsu-tunnel` from source if no release binary exists.
- Runs `cargo fmt --check`, `cargo check`, and `cargo build --release` on the VPS.
- Creates `/etc/katsu-tunnel/config.toml`.
- Creates `/var/lib/katsu-tunnel/db.sqlite3`.
- Seeds admin API token and saves it in `/root/.katsu/info`.
- Creates and starts systemd services for KatsuTunnel and Xray.
- Configures Nginx TLS reverse proxy and protocol routes.
- Obtains Let's Encrypt SSL when DNS is already pointed to the VPS; otherwise falls back to self-signed cert.

## After install

```bash
cat /root/.katsu/info
systemctl status katsu-tunnel --no-pager
systemctl status xray@ws xray@grpc xray@nontls --no-pager
```

Dashboard:

```text
https://YOUR_DOMAIN/dashboard
```

## Important DNS requirement

Before running the installer, point an A record for the main domain to the VPS IPv4 address. If using SlowDNS, also configure NS/subdomain records according to your DNS provider.
