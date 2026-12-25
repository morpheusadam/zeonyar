#!/usr/bin/env bash
# Signed Android release (APK + AAB) + plugin zip.
# Override any of these through the environment; defaults assume a ~/server layout.
set -eu
cd "$(dirname "$0")/../.."
TOOLS=${ZEONYAR_TOOLS:-${ZEOYAR_TOOLS:-$HOME/server/tools}}
export ANDROID_HOME=${ANDROID_HOME:-$TOOLS/android-sdk}
export ANDROID_SDK_ROOT=${ANDROID_SDK_ROOT:-$ANDROID_HOME}
export NDK_HOME=${NDK_HOME:-$ANDROID_HOME/ndk/27.2.12479018}
export JAVA_HOME=${JAVA_HOME:-$TOOLS/jdk/jdk-21.0.13.1+2}
export PATH=$HOME/.cargo/bin:$JAVA_HOME/bin:$PATH
BT=${BUILD_TOOLS:-$ANDROID_HOME/build-tools/36.0.0}
S=${ZEONYAR_SECRETS:-${ZEOYAR_SECRETS:-$HOME/server/secrets}}          # needs wpyar-upload.jks + wpyar-upload.pass
D=${ZEONYAR_DIST:-${ZEOYAR_DIST:-$HOME/server/zeoyar-dist}}
KS=${ZEONYAR_KEYSTORE:-${ZEOYAR_KEYSTORE:-$S/wpyar-upload.jks}}
KP=${ZEONYAR_KEYPASS_FILE:-${ZEOYAR_KEYPASS_FILE:-$S/wpyar-upload.pass}}
ALIAS=${ZEONYAR_KEY_ALIAS:-${ZEOYAR_KEY_ALIAS:-wpyar}}
TMP=${TMPDIR:-/tmp}
P=$(cat "$KP")
ver=$(sed -n "s/^ \* Version:[[:space:]]*//p" plugin/wpyar/wpyar.php | head -1 | tr -d "\r ")
mkdir -p "$D"; ./dev/tools/build-pwa.sh; ./dev/tools/build-plugin-zip.sh; cp app/src-tauri/assets/wpyar.zip "$D/zeonyar-connect.zip"; cp app/src-tauri/assets/wpyar.zip "$D/zeonyar-connect-$ver.zip"
./dev/tools/android-brand.sh
(cd app/src-tauri && cargo tauri android build --apk --aab --target aarch64)
G=app/src-tauri/gen/android/app/build/outputs
"$BT/zipalign" -f -p 4 $G/apk/universal/release/app-universal-release-unsigned.apk "$TMP/zeonyar-aligned.apk"
"$BT/apksigner" sign --v4-signing-enabled false --ks "$KS" --ks-key-alias "$ALIAS" --ks-pass pass:"$P" --key-pass pass:"$P" --out "$D/zeonyar-$ver.apk" "$TMP/zeonyar-aligned.apk"
cp $G/bundle/universalRelease/app-universal-release.aab "$D/zeonyar-$ver.aab"
jarsigner -keystore "$KS" -storepass "$P" -keypass "$P" "$D/zeonyar-$ver.aab" "$ALIAS" >/dev/null
ls -la "$D"
