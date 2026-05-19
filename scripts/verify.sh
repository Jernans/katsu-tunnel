#!/usr/bin/env bash
set -euo pipefail

bash -n install-ready.sh
bash -n scripts/install.sh

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo not found. Shell checks passed, but Rust compile checks were skipped."
  echo "Install Rust first: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  exit 0
fi

cargo fmt --all -- --check
cargo check --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked

echo "Verification completed successfully."
