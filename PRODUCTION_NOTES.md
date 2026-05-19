# KatsuTunnel Production Notes

## Fitur autoscript final

- One-click install dari GitHub: `Jernans/katsu-tunnel`.
- Domain diminta interaktif saat installer berjalan.
- NS SlowDNS diminta interaktif dengan default `ns.<domain>`.
- Installer mencoba download binary release `katsu-tunnel-linux-amd64` terlebih dahulu.
- Jika release belum ada, installer otomatis install Rust/Cargo dan build dari source.
- GitHub Actions melakukan format check, cargo check, clippy, build release, upload artifact, dan membuat release saat tag `v*` dibuat.
- Setup Xray WS, gRPC, NonTLS, Nginx, SSL, systemd, UFW, BadVPN, SlowDNS, NoobzVPN, UDP-ZIVPN, Squid, Dropbear, OpenVPN/Stunnel.
- Info instalasi disimpan di `/root/.katsu/info`.

## Batas verifikasi di environment ChatGPT

Shell syntax sudah bisa dicek, struktur file bisa diaudit, dan installer bisa diperiksa statis. Compile Rust real tetap harus divalidasi di GitHub Actions atau VPS karena environment ini tidak menyediakan `cargo/rustc`.

## Rekomendasi sebelum dipakai user malam ini

1. Push ke GitHub.
2. Jalankan GitHub Actions manual.
3. Buat tag release:

```bash
git tag v1.0.0
git push origin v1.0.0
```

4. Pastikan release punya asset `katsu-tunnel-linux-amd64`.
5. Jalankan installer di VPS fresh Ubuntu 22.04.
