# Tutorial Lengkap Setup KatsuTunnel dari HP Android

Panduan ini dibuat untuk alur paling praktis: HP Android + Termux + GitHub + VPS Ubuntu/Debian.

## 1. Yang harus disiapkan

- HP Android.
- Aplikasi Termux dari F-Droid, bukan Play Store.
- Akun GitHub.
- VPS baru, disarankan Ubuntu 22.04 x86_64.
- Domain atau subdomain, contoh `vpn.domain.com`.
- Untuk SlowDNS, siapkan NS subdomain, contoh `ns.vpn.domain.com` atau `ns.domain.com`.

## 2. Arahkan domain ke IP VPS

Di Cloudflare atau DNS provider:

1. Buat record `A`:
   - Name: `vpn`
   - IPv4 address: IP VPS
   - Proxy status: DNS only, jangan orange cloud.

2. Untuk SlowDNS, buat record NS:
   - Type: `NS`
   - Name: `ns` atau subdomain NS yang kamu pilih
   - Target: `vpn.domain.com`

Tunggu propagasi beberapa menit. Cek dari Termux:

```bash
pkg update -y
pkg install -y dnsutils
nslookup vpn.domain.com
```

IP yang keluar harus sama dengan IP VPS.

## 3. Upload project ke GitHub dari HP

Install alat di Termux:

```bash
pkg update -y
pkg install -y git unzip openssh curl
```

Clone repo:

```bash
git clone https://github.com/Jernans/katsu-tunnel.git
cd katsu-tunnel
```

Kalau kamu punya ZIP final di folder Download HP:

```bash
cp /sdcard/Download/katsu-tunnel-production-final.zip .
unzip -o katsu-tunnel-production-final.zip
```

Commit dan push:

```bash
git add .
git commit -m "production autoscript final"
git push origin main
```

Kalau GitHub minta login, gunakan Personal Access Token sebagai password.

## 4. Jalankan GitHub Actions build

Di browser HP:

1. Buka repo `https://github.com/Jernans/katsu-tunnel`.
2. Masuk tab **Actions**.
3. Pilih workflow **Build, Check, and Release**.
4. Klik **Run workflow** untuk cek compile.

Untuk membuat release binary otomatis:

```bash
git tag v1.0.0
git push origin v1.0.0
```

Setelah workflow selesai, GitHub Release akan punya file:

```text
katsu-tunnel-linux-amd64
```

Installer akan mengunduh binary ini otomatis. Kalau release belum ada, installer fallback compile dari source di VPS.

## 5. Login ke VPS dari HP

Dari Termux:

```bash
ssh root@IP_VPS
```

Update OS:

```bash
apt update && apt upgrade -y
```

## 6. Jalankan one-click installer

Di VPS:

```bash
bash <(curl -sSL https://raw.githubusercontent.com/Jernans/katsu-tunnel/main/install-ready.sh)
```

Installer akan meminta domain:

```text
Masukkan domain VPS, contoh panel.example.com:
```

Isi contoh:

```text
vpn.domain.com
```

Lalu installer meminta NS SlowDNS. Bisa tekan Enter untuk default:

```text
ns.vpn.domain.com
```

Setelah itu cek ringkasan, lalu pilih `Y`.

## 7. Setelah install selesai

Installer akan menampilkan:

- URL dashboard
- API token
- path config
- path database
- public key SlowDNS

Info penting juga tersimpan di VPS:

```bash
cat /root/.katsu/info
```

Dashboard:

```text
https://vpn.domain.com/dashboard
```

## 8. Cek status service

```bash
systemctl status katsu-tunnel --no-pager
systemctl status nginx --no-pager
systemctl status xray@ws --no-pager
systemctl status xray@grpc --no-pager
systemctl status xray@nontls --no-pager
```

Cek log jika error:

```bash
journalctl -u katsu-tunnel -n 100 --no-pager
journalctl -u nginx -n 100 --no-pager
journalctl -u xray@ws -n 100 --no-pager
```

## 9. Test port dari VPS

```bash
ss -tulpn | grep -E ':80|:443|:8080|:8880|:8081|:7300|:5300'
```

Test dashboard lokal:

```bash
curl -I http://127.0.0.1:8080/dashboard
curl -I https://vpn.domain.com/dashboard
```

## 10. Update autoscript nanti

Dari repo lokal Termux:

```bash
git pull
# edit file jika perlu
git add .
git commit -m "update autoscript"
git push origin main
```

Di VPS, install ulang atau update manual sesuai kebutuhan:

```bash
bash <(curl -sSL https://raw.githubusercontent.com/Jernans/katsu-tunnel/main/install-ready.sh)
```

## 11. Backup database

```bash
mkdir -p /root/katsu-backup
cp /var/lib/katsu-tunnel/db.sqlite3 /root/katsu-backup/db-$(date +%F-%H%M).sqlite3
```

Download backup ke HP dari Termux:

```bash
scp root@IP_VPS:/root/katsu-backup/db-*.sqlite3 /sdcard/Download/
```

## 12. Troubleshooting cepat

### SSL gagal

Pastikan domain DNS only dan mengarah ke IP VPS:

```bash
curl -4 ifconfig.me
nslookup vpn.domain.com
```

### Dashboard tidak terbuka

```bash
systemctl restart katsu-tunnel nginx
journalctl -u katsu-tunnel -n 80 --no-pager
nginx -t
```

### Xray tidak jalan

```bash
xray run -test -config /etc/xray/json/ws.json
journalctl -u xray@ws -n 80 --no-pager
```

### UFW memblokir akses

```bash
ufw status verbose
ufw allow 22
ufw allow 80
ufw allow 443
ufw reload
```

## 13. Command one-click paling penting

```bash
bash <(curl -sSL https://raw.githubusercontent.com/Jernans/katsu-tunnel/main/install-ready.sh)
```
