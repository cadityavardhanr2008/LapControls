#!/usr/bin/env bash
# Builds dist/LapControls_mac.zip; with the word install it also puts the app into /Applications and opens it. Needs Rust and Xcode's command line tools. Run tools/build-apk.sh first: the Mac app installs that file on devices.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
version=$(node -p 'require("./package.json").version')
test -f dist/LapControls.apk || { echo 'dist/LapControls.apk is missing: run tools/build-apk.sh first'; exit 1; }
cargo build --release --locked --quiet --manifest-path desktop/Cargo.toml
# put together outside this folder: a synced Desktop tags files, and codesign refuses tagged ones
app="$(mktemp -d)/LapControls.app"; res="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$res"
cp desktop/target/release/lapcontrols "$app/Contents/MacOS/LapControls"
cp dist/LapControls.apk "$res/"
cp -R panel "$res/panel" && cp -R desktop/window "$res/window"

# the now-playing helper, for perl to load
helper=desktop/vendor/mediaremote-adapter fw="$res/MediaRemoteAdapter.framework"
mkdir -p "$fw/Versions/A/Resources"
find "$helper/src" -path "$helper/src/test" -prune -o -name '*.m' -print0 | xargs -0 clang -dynamiclib -fobjc-arc -fvisibility=default -O2 -arch arm64 -arch x86_64 -mmacosx-version-min=12.0 \
  -I"$helper/src" -I"$helper/include" -framework Foundation -framework AppKit -framework UniformTypeIdentifiers \
  -install_name @rpath/MediaRemoteAdapter.framework/Versions/A/MediaRemoteAdapter -o "$fw/Versions/A/MediaRemoteAdapter"
ln -s A "$fw/Versions/Current"; ln -s Versions/Current/MediaRemoteAdapter "$fw/MediaRemoteAdapter"; ln -s Versions/Current/Resources "$fw/Resources"
plutil -create xml1 "$fw/Versions/A/Resources/Info.plist"
plutil -insert CFBundleIdentifier -string com.vandenbe.MediaRemoteAdapter "$fw/Versions/A/Resources/Info.plist"
plutil -insert CFBundleExecutable -string MediaRemoteAdapter "$fw/Versions/A/Resources/Info.plist"
plutil -insert CFBundlePackageType -string FMWK "$fw/Versions/A/Resources/Info.plist"
cp "$helper/mediaremote-adapter.pl" "$res/"
node tools/licences.mjs > "$res/licences.txt"

# icon
set=$(mktemp -d)/icon.iconset; mkdir "$set"
for size in 16 32 128 256 512; do
  sips -s format png -z $size $size site/favicon.svg --out "$set/icon_${size}x$size.png" >/dev/null
  sips -s format png -z $((size * 2)) $((size * 2)) site/favicon.svg --out "$set/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$res/icon.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.lapcontrols</string>
<key>CFBundleName</key><string>LapControls</string>
<key>CFBundleExecutable</key><string>LapControls</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSUIElement</key><true/>
<key>NSLocalNetworkUsageDescription</key><string>So your phone or tablet can find this Mac when you use LapControls over Wi-Fi.</string>
<key>NSBonjourServices</key><array><string>_lapcontrols._tcp</string></array>
<key>NSBluetoothAlwaysUsageDescription</key><string>So that you can switch Bluetooth, and connect your headphones, from your phone or tablet.</string>
<key>NSAudioCaptureUsageDescription</key><string>For the volume of each program, the equalizer, the moving bars and listening on your device. Nothing is recorded.</string>
<key>NSAppleEventsUsageDescription</key><string>So that keys on your device can restart, shut down or log out this Mac, and to find the YouTube playlist you are watching, if you switched that on.</string>
<key>NSAppTransportSecurity</key><dict><key>NSAllowsArbitraryLoadsForMedia</key><true/></dict>
<key>NSHighResolutionCapable</key><true/>
<key>NSHumanReadableCopyright</key><string>© $(date +%Y) C Aditya Vardhan Reddy</string>
</dict></plist>
PLIST
# shortcut: signed for this Mac only; other people's Macs will refuse it until it has an Apple Developer ID and notarization
own="$HOME/Library/Application Support/LapControls Signing" who=(-)
# the own certificate of tools/signing.sh; without it macOS takes each build for another app and forgets what was allowed
if [ -e "$own/ready" ]; then
  security unlock-keychain -p "$(cat "$own/password")" "$own/signing.keychain-db"
  who=("$(security find-identity "$own/signing.keychain-db" | grep -oE '[0-9A-F]{40}' | head -1)" --keychain "$own/signing.keychain-db")
fi
codesign --force --sign "${who[@]}" "$fw"; codesign --force --sign "${who[@]}" "$app"
codesign --verify --deep --strict "$app"
# in the project only a packed one, so that the Mac never has two LapControls. Without macOS's own side files (._), which break the seal when another program unpacks it
mkdir -p dist; rm -f dist/LapControls_mac.zip; ditto -c -k --norsrc --noextattr --keepParent "$app" dist/LapControls_mac.zip
[ "${1:-}" = install ] || { du -sh dist/LapControls_mac.zip; exit 0; }
to=/Applications/LapControls.app
if pgrep -x LapControls >/dev/null; then
  osascript -e 'tell application id "app.lapcontrols" to quit'
  for _ in $(seq 40); do pgrep -x LapControls >/dev/null || break; sleep .5; done
  ! pgrep -x LapControls >/dev/null || { echo 'LapControls is still running. Quit it, then try again'; exit 1; }
fi
mkdir -p "$to"; rsync -a --delete "$app/" "$to/"; codesign --verify --deep --strict "$to"; open "$to"
du -sh "$to"
