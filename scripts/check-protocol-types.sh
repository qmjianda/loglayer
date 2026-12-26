#!/usr/bin/env bash
# 校验 loglayer-protocol 生成的 TypeScript 类型与提交文件一致（CI 门禁）。
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
if ! command -v cargo >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi
cargo run --quiet -p loglayer-protocol --bin export-ts -- --check "${1:-frontend/src/generated}"
