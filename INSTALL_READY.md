# KatsuTunnel Install-Ready Notes

This package was patched to remove the known setup/build blockers found in the original ZIP.

## What was fixed

- Added missing `dashboard` module declaration.
- Fixed Axum server startup so WebSocket handlers using `ConnectInfo<SocketAddr>` work correctly.
- Removed SQLx compile-time macros from application queries. The project no longer requires `DATABASE_URL` or `.sqlx` cache at build time.
- Fixed a malformed SQL string in `create_session`.
- Reworked DB queries to runtime-bound SQLx calls.
- Fixed Xray inbound tag mismatch. Runtime account sync now targets tags like `vmess-ws`, `vless-grpc`, and `trojan-ws`, matching the shipped Xray JSON files.
- Added API-level validation for supported protocol/transport values.
- Added Xray sync on account create/delete/lock/unlock/status update for VMess/VLess/Trojan.
- Prevented duplicate Xray clients on repeated unlock/resync.
- Improved installer so it can:
  - install a local binary if present,
  - download a release binary,
  - or build from the current source directory / configured GitHub repo.
- Removed the hard-coded `GITHUB_USER/katsu-tunnel` placeholder from installer logic.
- Verified shell syntax of `scripts/install.sh` with `bash -n`.

## Important verification note

This environment does not include `cargo`/`rustc`, so the Rust code could not be compiled here. Compile verification must be done on a VPS or CI runner with Rust installed.

## Recommended VPS verification

```bash
cd /opt/katsu-tunnel
cargo build --release
sudo bash scripts/install.sh your-domain.com
systemctl status katsu-tunnel --no-pager
journalctl -u katsu-tunnel -n 100 --no-pager
```

## Runtime API check

After install, the generated master API token is saved in:

```bash
cat /root/.katsu/info
```

Test the API:

```bash
TOKEN="paste-token-here"
curl -H "X-Api-Token: $TOKEN" https://your-domain.com/api/v1/stats
```
