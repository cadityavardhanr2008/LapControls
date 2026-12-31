#!/usr/bin/env bash
# Once: makes the key that signs the public Android app, then builds the app with it. You choose the password; it is saved nowhere.
# Android takes updates only with the same key. Keep a copy of the file and the password: nobody can make them again.
set -euo pipefail
cd "$(dirname "$0")/.."
export JAVA_HOME="${LAPCONTROLS_JDK:-$(/usr/libexec/java_home -v 17)}" ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
key="${LAPCONTROLS_KEY:-$HOME/Library/Application Support/LapControls Signing/android.p12}"
[ -e "$key" ] && { echo "There is a key already, and it stays as it is: $key"; exit 1; }
[ -t 0 ] || { echo 'Run this in a terminal: it asks for a password'; exit 1; }
echo 'Choose a password for the Android key: at least 12 letters, digits or signs. It stays invisible while you type.'
while :; do
  read -rsp 'Password: ' password; echo
  LC_ALL=C; [[ $password =~ ^[\ -~]{12,}$ ]] || { echo 'At least 12, and only plain letters, digits and signs. Try again.'; continue; }
  read -rsp 'The same again: ' again; echo
  [ "$password" = "$again" ] && break; echo 'Those two were different. Try again.'
done
new="$key.new"; trap 'rm -f "$new"' EXIT; mkdir -p "$(dirname "$key")"; rm -f "$new"
mask=$(umask); umask 077 # the key is for this person only
# the name can be read by everyone who has the app, so it says no more than the app's own
KEY="$password" "$JAVA_HOME/bin/keytool" -genkeypair -keystore "$new" -storetype PKCS12 -storepass:env KEY -alias lapcontrols -keyalg RSA -keysize 4096 -validity 10950 -dname 'CN=LapControls' 2>/dev/null
umask "$mask"; mv "$new" "$key"; echo "The key is made: $key"; echo 'Building the app with it. This takes a minute.'
LAPCONTROLS_KEY="$key" LAPCONTROLS_KEY_PASSWORD="$password" tools/build-apk.sh
# devices that have the app with the test key take the new key only from a copy in which the old one vouches for it; it is for these devices, not for the public
old="$HOME/.android/debug.keystore"
if [ -f "$old" ]; then
  export KEY="$password"; signer="$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)/apksigner" move="$(dirname "$key")/LapControls_move.apk"; proof=$(mktemp); trap 'rm -f "$new" "$proof"' EXIT
  "$signer" rotate --out "$proof" --old-signer --ks "$old" --ks-pass pass:android --new-signer --ks "$key" --ks-pass env:KEY
  "$signer" sign --ks "$old" --ks-pass pass:android --next-signer --ks "$key" --ks-pass env:KEY --lineage "$proof" --rotation-min-sdk-version 29 --v4-signing-enabled false --out "$move" dist/LapControls.apk
fi
echo; echo 'Done. Now copy the key file to a safe place outside this Mac, and keep the password in your password manager.'
