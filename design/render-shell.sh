#!/bin/bash
# Render shell screens (login/code/tab shell...) x light/dark x fa/en to design/goldens/shell-rs. Needs `trunk build` of app/ui first.
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:$PATH"
cd "$(dirname "$0")/.." || exit 1
(cd app/ui && flock /tmp/wpyar-build.lock trunk build --release >/dev/null 2>&1) || { echo "FAIL trunk"; exit 1; }
OUT=${GOLDEN_OUT:-$PWD/design/goldens/shell-rs}; mkdir -p $OUT
D=$PWD/app/ui/dist
(cd "$D" && python3 -m http.server 18765 >/dev/null 2>&1 & echo $! >/tmp/wy-http.pid); sleep 1
CH="chromium-browser --headless=new --no-sandbox --disable-gpu --hide-scrollbars --force-device-scale-factor=2 --window-size=390,844 --virtual-time-budget=4000"
for s in onboarding onboarding2 onboarding3 login direct code main0 main0err posts posteditor products productedit orders orderdetail more comments messages notifs media sites settings notifset lock lockbio plugins; do
 for t in light dark; do for l in fa en; do
  case $s in
  posts) H="main1&demo=1";; posteditor) H="main1&demo=1&edit=0";; main0) H="main0&demo=1";;
  products) H="main2&demo=1";; productedit) H="main2&demo=1&sel=1";; orders) H="main3&demo=1";; orderdetail) H="main3&demo=1&sel=1";; more) H="main4&demo=1";; comments) H="main4&demo=1&sel=1";; messages) H="main4&demo=1&sel=2";; notifs) H="main4&demo=1&sel=3";; media) H="main4&demo=1&sel=4";; sites) H="main4&demo=1&sel=5";; plugins) H="main4&demo=1&sel=8";; settings) H="main4&demo=1&sel=6";; notifset) H="main4&demo=1&sel=7";; lock) H="main0&demo=1&lock=1";; lockbio) H="main0&demo=1&lock=1&bio=1";;
  *) H="$s";;
 esac
  $CH --screenshot=$OUT/$s-$t-$l.png "http://127.0.0.1:18765/index.html#screen=$H&lang=$l&theme=$t" >/dev/null 2>&1
 done; done
done
kill "$(cat /tmp/wy-http.pid)" 2>/dev/null
ls $OUT | wc -l
