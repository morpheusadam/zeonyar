#!/usr/bin/env bash
# Builds the installable plugin zip the app bundles (deterministic: same sources = same bytes).
set -eu
cd "$(dirname "$0")/../.."
out=app/src-tauri/assets
mkdir -p "$out"
ver=$(sed -n 's/^ \* Version:[[:space:]]*//p' plugin/wpyar/wpyar.php | head -1 | tr -d '\r ')
[ -n "$ver" ] || { echo "FAIL no plugin version"; exit 1; }
python3 - "$out/wpyar.zip" <<'PY'
import os, sys, zipfile
dst = sys.argv[1]
root = "plugin/wpyar"
files = sorted(os.path.join(d, f) for d, _, fs in os.walk(root) for f in fs)
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as z:
    for p in files:
        zi = zipfile.ZipInfo("wpyar/" + os.path.relpath(p, root), (2026, 1, 1, 0, 0, 0))
        zi.compress_type = zipfile.ZIP_DEFLATED
        zi.external_attr = 0o644 << 16
        z.writestr(zi, open(p, "rb").read())
PY
printf '%s' "$ver" > "$out/wpyar.version"
[ -f plugin/wpyar/pwa/index.html ] && echo "pwa included" || echo "pwa NOT built (run dev/tools/build-pwa.sh first)"
echo "OK wpyar-$ver.zip $(wc -c < "$out/wpyar.zip") bytes"
