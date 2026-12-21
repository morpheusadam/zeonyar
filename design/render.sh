#!/bin/bash
# usage: render.sh [screen ...]   renders light-fa, dark-en (+ light-en for key screens) to design/goldens/screens
cd ~/server/projects/wpyar-wt-screens/design
CH="chromium-browser --headless=new --no-sandbox --disable-gpu --hide-scrollbars --force-device-scale-factor=2 --window-size=390,844 --virtual-time-budget=3000"
ALL="onboarding-1 onboarding-2 onboarding-3 pair-scan pair-manual pair-error connect connect-error site-switcher drawer dashboard-noplugin posts-list post-editor products-list product-quick-edit orders-list order-detail more notifications settings settings-appearance app-lock state-empty state-error state-offline"
KEY="dashboard dashboard-noplugin login login-error posts-list product-quick-edit order-detail drawer connect"
LIST="${@:-$ALL}"
mkdir -p goldens/screens
for s in $LIST; do
  for v in light-fa dark-en; do
    t=${v%-*}; l=${v#*-}
    $CH --screenshot=goldens/screens/$s-$v.png "file://$PWD/screens/index.html?s=$s&theme=$t&lang=$l&shot=1" >/dev/null 2>&1
  done
  case " $KEY " in *" $s "*) $CH --screenshot=goldens/screens/$s-light-en.png "file://$PWD/screens/index.html?s=$s&theme=light&lang=en&shot=1" >/dev/null 2>&1;; esac
done
# home goldens from gallery
if [ -z "$1" ]; then
for v in light-fa dark-fa light-en dark-en; do
  t=${v%-*}; l=${v#*-}
  $CH --screenshot=goldens/home-$v.png "file://$PWD/gallery.html?theme=$t&lang=$l&shot=1&home=1" >/dev/null 2>&1
done
fi
ls goldens/screens | wc -l
