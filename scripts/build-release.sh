#!/usr/bin/env bash
# 构建单二进制发行产物（内嵌前端）：npm run build → cargo build --release --features embed-frontend。
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"

if [ "${1:-}" = "--clean-install" ] || [ ! -d node_modules ]; then
    npm ci
fi
npm run build
cargo build --release -p loglayer-local --features embed-frontend

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
mkdir -p dist_release
if [ -f target/release/loglayer.exe ]; then
    BIN=target/release/loglayer.exe
    TARGET=windows-x86_64
    OUT="dist_release/loglayer-${VERSION}-${TARGET}.exe"
else
    BIN=target/release/loglayer
    TARGET=linux-x86_64
    OUT="dist_release/loglayer-${VERSION}-${TARGET}"
fi
cp "$BIN" "$OUT"
echo "[build-release] $OUT"
node scripts/smoke.mjs "$OUT"
