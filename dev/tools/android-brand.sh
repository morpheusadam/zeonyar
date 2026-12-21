#!/usr/bin/env bash
# Apply brand icons + dark splash to the generated Android project (gen/ is not tracked).
# Run after `cargo tauri android init` and before building.
set -euo pipefail
R="$(cd "$(dirname "$0")/../.." && pwd)/app/src-tauri"
RES="$R/gen/android/app/src/main/res"
[ -d "$RES" ] || { echo "no gen/android yet"; exit 0; }
cp -r "$R/icons/android/mipmap-"* "$RES/"
cp "$R/icons/android/values/ic_launcher_background.xml" "$RES/values/"
rm -f "$RES/drawable-v24/ic_launcher_foreground.xml" "$RES/drawable/ic_launcher_background.xml"
mkdir -p "$RES/drawable" "$RES/values-night" "$RES/values-v31"
cat > "$RES/drawable/splash.xml" <<X
<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
  <item android:drawable="@color/ic_launcher_background"/>
  <item android:gravity="center" android:width="160dp" android:height="160dp">
    <bitmap android:src="@mipmap/ic_launcher_foreground" android:gravity="fill"/>
  </item>
</layer-list>
X
for d in values values-night; do
cat > "$RES/$d/themes.xml" <<X
<resources>
    <style name="Theme.wpyar" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:windowBackground">@drawable/splash</item>
        <item name="android:statusBarColor">@color/ic_launcher_background</item>
        <item name="android:navigationBarColor">@color/ic_launcher_background</item>
    </style>
</resources>
X
done
cat > "$RES/values-v31/themes.xml" <<X
<resources>
    <style name="Theme.wpyar" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:windowBackground">@drawable/splash</item>
        <item name="android:windowSplashScreenBackground">@color/ic_launcher_background</item>
        <item name="android:windowSplashScreenAnimatedIcon">@mipmap/ic_launcher_foreground</item>
        <item name="android:statusBarColor">@color/ic_launcher_background</item>
        <item name="android:navigationBarColor">@color/ic_launcher_background</item>
    </style>
</resources>
X
cat "$R/android-proguard.pro" > "$R/gen/android/app/proguard-rules.pro"
sed -i "s|<string name=\"app_name\">[^<]*</string>|<string name=\"app_name\">ZeonYar</string>|" "$RES/values/strings.xml"
sed -i "s|<string name=\"main_activity_title\">[^<]*</string>|<string name=\"main_activity_title\">ZeonYar</string>|" "$RES/values/strings.xml"
# QR: use the BUNDLED ML Kit barcode model (the Play-Services one downloads its model later and never fired on test phones)
G="$R/gen/android/app/build.gradle.kts"
if ! grep -q "wpyar-bundled-mlkit" "$G"; then cat >> "$G" <<'GR'
// wpyar-bundled-mlkit
configurations.all { exclude(group = "com.google.android.gms", module = "play-services-mlkit-barcode-scanning") }
dependencies { implementation("com.google.mlkit:barcode-scanning:17.3.0") }
GR
fi
echo "android brand applied"
