#!/bin/bash
cd ~/server/projects/wpyar-wt-screens/design
CH=$(grep "^CH=" render.sh | sed 's/^CH=//; s/^"//; s/"$//')
ALL=$(grep '^ALL=' render.sh | sed 's/^ALL="//; s/"$//')
run(){ eval "$CH --window-size=${3:-390},844 --dump-dom \"file://$PWD/screens/index.html?s=$1&theme=light&lang=fa&audit=1&$2\"" 2>/dev/null | grep -o '<title>[^<]*' | sed 's/<title>//'; }
for s in $ALL; do echo "$s: $(run $s '' | cut -c1-230)"; done
echo "--375"; for s in posts-list order-detail connect; do echo "$s: $(run $s 'w=375' 375 | cut -c1-230)"; done
echo "--fs2"; for s in orders-list connect; do echo "$s: $(run $s 'fs=2' | cut -c1-230)"; done
