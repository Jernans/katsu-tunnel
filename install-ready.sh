#!/usr/bin/env bash
set -euo pipefail

# Katsu Tunnel one-click installer
# Usage:
#   bash <(curl -sSL https://raw.githubusercontent.com/Jernans/katsu-tunnel/main/install-ready.sh)
# Domain will be requested interactively after the installer starts.

GITHUB_REPO="${GITHUB_REPO:-Jernans/katsu-tunnel}"
BRANCH="${BRANCH:-main}"
RAW_BASE="https://raw.githubusercontent.com/${GITHUB_REPO}/${BRANCH}"
TMP_DIR="/tmp/katsu-tunnel-installer"

if [[ $EUID -ne 0 ]]; then
  echo "Please run as root. Example:"
  echo "  sudo bash -c 'curl -sSL ${RAW_BASE}/install-ready.sh | bash'"
  exit 1
fi

DOMAIN="${1:-}"
if [[ -z "$DOMAIN" ]]; then
  read -rp "Masukkan domain VPS, contoh panel.example.com: " DOMAIN
fi
if [[ -z "$DOMAIN" ]]; then
  echo "Domain wajib diisi."
  exit 1
fi

command -v curl >/dev/null 2>&1 || {
  apt-get update
  apt-get install -y curl ca-certificates
}

rm -rf "$TMP_DIR"
mkdir -p "$TMP_DIR/scripts"

curl -fsSL "${RAW_BASE}/scripts/install.sh" -o "$TMP_DIR/scripts/install.sh"
chmod +x "$TMP_DIR/scripts/install.sh"

cd "$TMP_DIR"
export GITHUB_REPO
export BRANCH
bash scripts/install.sh "$DOMAIN"
