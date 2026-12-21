#!/usr/bin/env bash
# Builds the ZeonYar web app (PWA) into plugin/wpyar/pwa/, which the plugin serves at SITE/wpyar-app/.
# Inline scripts are moved to files so the strict CSP (script-src 'self') holds.
set -eu
cd "$(dirname "$0")/../.."
out=plugin/wpyar/pwa
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
(
  cd app/ui
  flock /tmp/wpyar-build.lock trunk build --release --public-url ./ --dist "$tmp"
)
python3 - "$tmp" <<'PY'
import re, sys, os
d = sys.argv[1]
p = os.path.join(d, "index.html")
html = open(p, encoding="utf-8").read()
n = 0
def repl(m):
    global n
    attrs, body = m.group(1), m.group(2)
    if "src=" in attrs or not body.strip():
        return m.group(0)
    n += 1
    name = "init-%d.js" % n
    open(os.path.join(d, name), "w", encoding="utf-8").write(body)
    return '<script%s src="%s"></script>' % (attrs, name)
html = re.sub(r"<script([^>]*)>(.*?)</script>", repl, html, flags=re.S)
if re.search(r"<script(?![^>]*\bsrc=)[^>]*>\s*\S", html) or re.search(r"\son[a-z]+=\"", html):
    sys.exit("FAIL inline script left in index.html")
open(p, "w", encoding="utf-8").write(html)
print("externalised %d inline script(s)" % n)
PY
mkdir -p "$out"
find "$out" -mindepth 1 ! -name .gitkeep -delete
cp -r "$tmp"/. "$out"/
echo "OK pwa $(du -sk "$out" | cut -f1) KB in $out"
