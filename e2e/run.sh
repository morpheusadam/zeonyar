#!/usr/bin/env bash
# E2E gate: build the Leptos CSR bundle (unless SKIP_BUILD=1), then run Playwright (Pixel 7, RTL).
# Tauri IPC is mocked in the page; no phone, WordPress or network is needed (after npm ci).
set -euo pipefail
cd "$(dirname "$0")"
[ -d node_modules ] || npm ci --no-audit --no-fund
if [ "${SKIP_BUILD:-0}" != 1 ]; then
  (cd ../app/ui && flock /tmp/wpyar-build.lock trunk build --release --dist ../../e2e/.dist >/tmp/wpyar-e2e-trunk.log 2>&1) || { tail -15 /tmp/wpyar-e2e-trunk.log; exit 1; }
fi
python3 gen-fixtures.py >/dev/null
npx playwright test "$@"
