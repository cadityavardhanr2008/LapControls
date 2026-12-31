#!/usr/bin/env bash
# Builds the Android app into dist/LapControls.apk. Needs JDK 17 and the Android SDK.
# With the key of tools/android-key.sh it asks for the password. With the word test it signs with this computer's test key instead, into dist/LapControls_test.apk.
set -euo pipefail
cd "$(dirname "$0")/.."
export JAVA_HOME="${LAPCONTROLS_JDK:-$(/usr/libexec/java_home -v 17)}" ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
key="${LAPCONTROLS_KEY:-$HOME/Library/Application Support/LapControls Signing/android.p12}" to=dist/LapControls.apk password="${LAPCONTROLS_KEY_PASSWORD:-}"
unset LAPCONTROLS_KEY_PASSWORD # only the two programs that need it get it, not Gradle, which stays in memory
if [ "${1:-}" = test ]; then key='' to=dist/LapControls_test.apk; fi
if [ -f "$key" ]; then
  if [ -z "$password" ]; then
    [ -t 0 ] || { echo 'The Android key needs its password: run tools/build-apk.sh in a terminal, or tools/build-apk.sh test for the test key'; exit 1; }
    read -rsp 'Password of the Android key (stays invisible): ' password; echo
  fi
  KEY="$password" "$JAVA_HOME/bin/keytool" -list -keystore "$key" -storepass:env KEY >/dev/null 2>&1 || { echo 'That is not the password. Nothing was built'; exit 1; }
fi
(cd android && ./gradlew :app:lintRelease :app:assembleRelease --console=plain -q </dev/null)
mkdir -p dist; made=android/app/build/outputs/apk/release/app-release.apk
if [ -f "$key" ]; then
  KEY="$password" "$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)/apksigner" sign --ks "$key" --ks-pass env:KEY --v4-signing-enabled false --out "$made.signed" "$made"
  made="$made.signed"
fi
cp "$made" "$to"; ls -l "$to"
