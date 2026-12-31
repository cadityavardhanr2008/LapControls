#!/usr/bin/env bash
# Builds dist/LapControls_VERSION_CPU.zip for Windows, and with NSIS installed also dist/LapControls_VERSION_CPU_setup.exe. Works on macOS and Linux.
# Needs Rust with the target below, Node, and llvm-mingw (github.com/mstorsjo/llvm-mingw) in the PATH. Run tools/build-apk.sh first. Takes x86_64 (the usual) or aarch64.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
arch=${1:-x86_64} version=$(node -p 'require("./package.json").version')
case $arch in x86_64) cpu=x64;; aarch64) cpu=arm64;; *) echo "No package for $arch yet"; exit 1;; esac
target=$arch-pc-windows-gnullvm
test -f dist/LapControls.apk || { echo 'dist/LapControls.apk is missing: run tools/build-apk.sh first'; exit 1; }
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
app="$work/LapControls" res="$work/LapControls/resources"; mkdir -p "$res" dist

# the icon and what Windows shows about the file. An .ico may hold a .png as it is
node -e '
const fs = require("fs"), png = fs.readFileSync("panel/icon.png"), side = Math.min(png.readUInt32BE(16), 256) % 256, head = Buffer.alloc(22);
head.writeUInt16LE(1, 2); head.writeUInt16LE(1, 4); head[6] = head[7] = side; head.writeUInt16LE(1, 10); head.writeUInt16LE(32, 12); head.writeUInt32LE(png.length, 14); head.writeUInt32LE(22, 18);
fs.writeFileSync(process.argv[1], Buffer.concat([head, png]));' "$work/icon.ico"
# sharp on every screen, today's buttons, and no question for an administrator
cat > "$work/app.manifest" <<'XML'
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
</assembly>
XML
cat > "$work/about.rc" <<RC
#pragma code_page(65001)
1 ICON "icon.ico"
1 24 "app.manifest"
1 VERSIONINFO FILEVERSION ${version//./,},0 PRODUCTVERSION ${version//./,},0
{ BLOCK "StringFileInfo" { BLOCK "040904B0" {
  VALUE "FileDescription", "LapControls"  VALUE "ProductName", "LapControls"  VALUE "FileVersion", "$version"  VALUE "ProductVersion", "$version"
  VALUE "CompanyName", "C Aditya Vardhan Reddy"  VALUE "LegalCopyright", "© $(date +%Y) C Aditya Vardhan Reddy"  VALUE "OriginalFilename", "LapControls.exe" } }
  BLOCK "VarFileInfo" { VALUE "Translation", 0x409, 1200 } }
RC
(cd "$work" && "$arch-w64-mingw32-windres" about.rc -O coff -o about.o)

upper=$(echo "${target//-/_}" | tr a-z A-Z)
# some kinds of Windows come without these two, and have to start it all the same
export "CARGO_TARGET_${upper}_LINKER=$arch-w64-mingw32-clang" "CARGO_TARGET_${upper}_RUSTFLAGS=-C link-arg=$work/about.o -C target-feature=+crt-static -C link-arg=-Wl,-delayload,mfplat.dll,-delayload,wlanapi.dll -C link-arg=-ldelayimp"
export "CC_${target//-/_}=$arch-w64-mingw32-clang" "CXX_${target//-/_}=$arch-w64-mingw32-clang++" "AR_${target//-/_}=$arch-w64-mingw32-ar"
cargo build --release --locked --quiet --target "$target" --manifest-path desktop/Cargo.toml
built="${CARGO_TARGET_DIR:-desktop/target}/$target/release"
cp "$built/lapcontrols.exe" "$app/LapControls.exe"
# only what Windows doesn't bring along itself
for dll in libunwind.dll WebView2Loader.dll; do
  "$arch-w64-mingw32-objdump" -p "$app/LapControls.exe" | grep -qi "DLL Name: $dll" || continue
  found=$(find "$built" "$(dirname "$(command -v "$arch-w64-mingw32-clang")")/../$arch-w64-mingw32/bin" -name "$dll" | grep -E "$([ $dll = WebView2Loader.dll ] && { [ $cpu = x64 ] && echo '/x64/|release/WebView' || echo '/arm64/|release/WebView'; } || echo .)" | head -1)
  cp "$found" "$app/"
done
cp dist/LapControls.apk "$res/" && cp -r panel desktop/window desktop/browser "$res/"
node tools/licences.mjs "$target" > "$res/licences.txt"
find "$app" \( -name '._*' -o -name .DS_Store \) -delete

zip="$PWD/dist/LapControls_${version}_$cpu.zip"; rm -f "$zip"
(cd "$work" && zip -qr -X "$zip" LapControls)
if command -v makensis >/dev/null; then
  makensis -V2 -INPUTCHARSET UTF8 "-DVERSION=$version" "-DFROM=$app" "-DICON=$work/icon.ico" "-DOUT=$PWD/dist/LapControls_${version}_${cpu}_setup.exe" tools/windows.nsi
else echo 'No installer: makensis is missing'; fi
ls -lh dist/LapControls_"$version"_"$cpu"*
