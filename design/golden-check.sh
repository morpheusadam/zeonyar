#!/bin/bash
# Re-render shell goldens to a temp dir and compare with design/goldens/shell-rs (PIL, <0.5% differing pixels). Prints pass/fail + counts.
cd "$(dirname "$0")/.." || exit 1
T=$(mktemp -d); GOLDEN_OUT=$T bash design/render-shell.sh >/dev/null 2>&1
python3 - "$T" design/goldens/shell-rs <<"PY"
import sys, os
from PIL import Image, ImageChops
new, gold = sys.argv[1:3]
bad = 0; n = 0
for f in sorted(os.listdir(gold)):
    if not f.endswith(".png"): continue
    n += 1
    p = os.path.join(new, f)
    if not os.path.exists(p): print("MISSING", f); bad += 1; continue
    a = Image.open(p).convert("RGB"); b = Image.open(os.path.join(gold, f)).convert("RGB")
    if a.size != b.size: print("SIZE", f); bad += 1; continue
    d = ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v > 24 else 0)
    frac = sum(d.histogram()[255:]) / (a.size[0] * a.size[1])
    if frac > 0.005: print("DIFF %.2f%%" % (frac * 100), f); bad += 1
print(("FAIL" if bad else "PASS") + " goldens %d/%d" % (n - bad, n))
sys.exit(1 if bad else 0)
PY
rc=$?; rm -rf "$T"; exit $rc
