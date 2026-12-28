#!/usr/bin/env bash
# 本地/CI 统一验证入口：任一步失败立即非 0 退出。
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$PATH"

echo "[verify] cargo test --workspace"
cargo test --workspace
echo "[verify] python launcher tests"
python3 -m unittest discover -s python/tests -v
echo "[verify] protocol:check"
npm run protocol:check
echo "[verify] tsc --noEmit"
npx tsc --noEmit
echo "[verify] lint"
npm run lint
echo "[verify] format:check"
npm run format:check
echo "[verify] vitest"
npm test
echo "[verify] build"
npm run build
echo "[verify] OK"
