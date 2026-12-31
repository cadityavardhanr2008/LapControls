#!/usr/bin/env bash
# Builds dist/lapcontrols_VERSION_CPU.deb and .tar.gz on Linux. Needs Rust, Node, and the packages named in README.md.
# Run tools/build-apk.sh first, or copy dist/LapControls.apk here: the app installs that file on devices. Takes another kind of computer as a target, such as x86_64-unknown-linux-gnu.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
target=${1:-$(rustc -vV | sed -n 's/^host: //p')} version=$(node -p 'require("./package.json").version')
case $target in x86_64*) cpu=amd64;; aarch64*) cpu=arm64;; *) echo "No package for $target yet"; exit 1;; esac
test -f dist/LapControls.apk || { echo 'dist/LapControls.apk is missing: run tools/build-apk.sh first'; exit 1; }
cargo build --release --locked --quiet --target "$target" --manifest-path desktop/Cargo.toml
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
pack="$work/pack" plain="$work/LapControls" res="$work/res"
mkdir -p "$res" "$pack/DEBIAN" "$pack/usr/bin" "$pack/usr/share/applications" "$pack/usr/share/icons/hicolor/scalable/apps" "$pack/usr/share/doc/lapcontrols" "$plain"
cp dist/LapControls.apk "$res/" && cp -r panel desktop/window desktop/browser "$res/"
node tools/licences.mjs "$target" > "$res/licences.txt"
find "$res" -name '._*' -delete

# without a package: a folder to put anywhere
install -m 755 "desktop/target/$target/release/lapcontrols" "$plain/lapcontrols"
cp -r "$res" "$plain/resources"
mkdir -p dist
tar -C "$work" --owner=0 --group=0 -czf "dist/lapcontrols_${version}_$cpu.tar.gz" LapControls

# for Debian, Ubuntu, Mint and others of that family
install -m 755 "$plain/lapcontrols" "$pack/usr/bin/lapcontrols"
cp -r "$res" "$pack/usr/share/lapcontrols"
cp site/favicon.svg "$pack/usr/share/icons/hicolor/scalable/apps/app.lapcontrols.svg"
printf 'LapControls © %s C Aditya Vardhan Reddy\nThe licences of the libraries inside are in /usr/share/lapcontrols/licences.txt\n' "$(date +%Y)" > "$pack/usr/share/doc/lapcontrols/copyright"
cat > "$pack/usr/share/applications/app.lapcontrols.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=LapControls
Comment=Your phone or tablet as a touch dashboard for this computer
Exec=lapcontrols
Icon=app.lapcontrols
Categories=Utility;
StartupWMClass=lapcontrols
DESKTOP
cat > "$pack/DEBIAN/control" <<CONTROL
Package: lapcontrols
Version: $version
Architecture: $cpu
Maintainer: C Aditya Vardhan Reddy
Installed-Size: $(du -sk "$pack/usr" | cut -f1)
Depends: libc6 (>= 2.36), libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0, libayatana-appindicator3-1 | libappindicator3-1, libxdo3, pulseaudio-utils, gstreamer1.0-tools, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-plugins-ugly
Recommends: adb, gstreamer1.0-pipewire, sound-theme-freedesktop, at-spi2-core, network-manager, bluez, speech-dispatcher
Section: utils
Priority: optional
Description: Your phone or tablet as a touch dashboard for this computer
 Shows music, sound, programs, shortcuts, calls and more on a phone or tablet,
 by USB cable or over Wi-Fi.
CONTROL
dpkg-deb --root-owner-group --build "$pack" "dist/lapcontrols_${version}_$cpu.deb" >/dev/null
ls -lh dist/lapcontrols_"$version"_"$cpu".*
