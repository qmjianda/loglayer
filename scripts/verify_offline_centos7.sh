#!/bin/bash
# 在 manylinux2014（glibc 2.17）容器中验证 CentOS 7 离线包。
set -euo pipefail

cd /tmp
rm -rf LogLayer-*-centos7-x86_64
tar -xzf /dist/LogLayer-*-centos7-x86_64-offline.tar.gz
BUNDLE=$(ls -d /tmp/LogLayer-*-centos7-x86_64 | head -1)
PY="$BUNDLE/python/bin/python3.12"
RG="$BUNDLE/app/site-packages/loglayer/assets/bin/linux/rg"

"$PY" --version
"$RG" --version

"$BUNDLE/start.sh" --no-browser --port 12399 &
PID=$!
trap 'kill "$PID" 2>/dev/null || true' EXIT

for _ in $(seq 1 100); do
    if "$PY" -c "import urllib.request; print(urllib.request.urlopen('http://127.0.0.1:12399/api/version', timeout=1).read().decode())"; then
        exit 0
    fi
    sleep 0.2
done

echo "[offline] server did not become ready" >&2
exit 1
