#!/bin/bash
# UI polish audit: render every shell screen in several accessibility variants (text 200%, reduce motion/transparency, dark, fa/en)
# in headless Chromium and print overflow, clipped text, small tap targets, low contrast, unnamed buttons. Prints only findings.
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.." || exit 1
(cd app/ui && flock /tmp/wpyar-build.lock trunk build --release >/dev/null 2>&1) || { echo "FAIL trunk"; exit 1; }
A=/tmp/wy-audit; rm -rf $A; cp -r app/ui/dist $A
python3 - "$A" <<"PY"
import sys
p=sys.argv[1]+"/index.html"; s=open(p).read()
js=open("design/audit-inject.js").read()
s=s.replace("</head>","<style>html[data-audit-fs]{font-size:200% !important}</style></head>",1) if "</head>" in s else s
s=s.replace("</body>","<script>"+js+"</script></body>",1)
open(p,"w").write(s)
PY
(cd $A && python3 -m http.server 18766 >/dev/null 2>&1 & echo $! >/tmp/wy-audit.pid); sleep 1
CH="chromium-browser --headless=new --no-sandbox --disable-gpu --hide-scrollbars --window-size=390,844 --virtual-time-budget=4000 --dump-dom"
SCREENS="${SCREENS:-onboarding login direct code main0 main0err posts posteditor products productedit orders orderdetail more comments messages notifs media sites settings notifset lock lockbio}"
VARIANTS="${VARIANTS:-fa:light:fs fa:dark:rm en:dark:fs en:light:}"
for v in $VARIANTS; do IFS=: read l t f <<<"$v"
 for s in $SCREENS; do
  case $s in
  posts) H="main1&demo=1";; posteditor) H="main1&demo=1&edit=0";; main0) H="main0&demo=1";;
  products) H="main2&demo=1";; productedit) H="main2&demo=1&sel=1";; orders) H="main3&demo=1";; orderdetail) H="main3&demo=1&sel=1";;
  more) H="main4&demo=1";; comments) H="main4&demo=1&sel=1";; messages) H="main4&demo=1&sel=2";; notifs) H="main4&demo=1&sel=3";; media) H="main4&demo=1&sel=4";; sites) H="main4&demo=1&sel=5";;
  settings) H="main4&demo=1&sel=6";; notifset) H="main4&demo=1&sel=7";; lock) H="main0&demo=1&lock=1";; lockbio) H="main0&demo=1&lock=1&bio=1";;
  *) H="$s";;
  esac
  R=$($CH "http://127.0.0.1:18766/index.html#screen=$H&lang=$l&theme=$t&audit=$f" 2>/dev/null | grep -o '<pre id="wyaudit">[^<]*' | sed 's/<pre id="wyaudit">//; s/&quot;/"/g')
  [ "$R" = '{"ovf":[],"clip":[],"tap":[],"con":[],"noname":[]}' ] || echo "$l-$t-$f $s: $R"
 done
done
kill "$(cat /tmp/wy-audit.pid)" 2>/dev/null; echo done
