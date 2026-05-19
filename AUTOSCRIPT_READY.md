# KatsuTunnel Autoscript Ready

## Fungsi Cargo

Cargo adalah package manager dan build tool Rust. Di project ini Cargo wajib ada jika binary `katsu-tunnel` belum tersedia dari GitHub Release. Cargo akan:

- mengunduh dependency dari `Cargo.toml`
- menjalankan format/check/build
- membuat binary production di `target/release/katsu-tunnel`

## Cara install dari ZIP ini di VPS

```bash
apt update && apt install -y unzip
unzip katsu-tunnel-autoscript-ready.zip
cd katsu-tunnel
sudo bash install-ready.sh domain-anda.com
```

Atau langsung:

```bash
sudo bash scripts/install.sh domain-anda.com
```

## Apa yang dilakukan autoscript

- install system package
- install Rust/Cargo otomatis
- install/build Xray
- generate config Xray
- setup SSH, Dropbear, UDP gateway
- setup OpenVPN, Stunnel, SlowDNS
- setup SSL dan Nginx
- build `katsu-tunnel` dari source jika binary release belum ada
- menjalankan `cargo fmt --check`, `cargo check`, `cargo build --release`
- install binary ke `/usr/local/bin/katsu-tunnel`
- generate `/etc/katsu-tunnel/config.toml`
- migrasi SQLite database
- seed master API token
- setup systemd service
- membuka port UFW

## Setelah install

Lihat info admin:

```bash
cat /root/.katsu/info
```

Cek service:

```bash
systemctl status katsu-tunnel --no-pager
journalctl -u katsu-tunnel -n 100 --no-pager
```

Restart:

```bash
systemctl restart katsu-tunnel nginx xray@ws xray@grpc xray@nontls
```

## Catatan penting

Pastikan domain sudah mengarah ke IP VPS sebelum menjalankan installer agar SSL Let's Encrypt berhasil. Jika belum, installer akan memakai self-signed certificate sementara.
