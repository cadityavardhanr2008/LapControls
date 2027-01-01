# Building LapControls

You need Node 20, for the Android app JDK 17 and the Android SDK, and for the Mac app Rust and Xcode's command line tools.

```bash
tools/build-apk.sh   # makes dist/LapControls.apk
tools/signing.sh     # once on a Mac: a signing certificate only for LapControls, so macOS remembers its permissions
tools/build-mac.sh   # makes dist/LapControls_mac.zip, with the Android app inside it; with “install” it also puts it into Applications
tools/build-linux.sh            # on Linux: makes a .deb and a .tar.gz in dist/
tools/build-windows.sh x86_64   # or aarch64; on a Mac or Linux with llvm-mingw: a .zip, and an installer if NSIS is there
npm run serve        # builds the website and opens it at http://127.0.0.1:8790
(cd desktop && cargo test)   # the Mac app; add `-- --ignored` to ask lrclib.net for a real song
```

On Linux the build needs Rust, Node and `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev libxdo-dev`.

Build the Android app first, because every computer's app and the website carry a copy of it. The finished website is `dist/site`, which any static host can serve.

## How the connection is kept private

The Android app uses TLS 1.3 by cable and Wi-Fi, and the device accepts only this Mac's own certificate. The first time a device is plugged in it gets that certificate and a random key of its own through `adb`, and only `adb` may hand the Android app a key without asking. A scanned code hands over the same, but then the app asks first. Anything that connects without a key is cut off. The Mac listens on Wi-Fi only while “Connect over Wi-Fi” is on. “Forget” makes a device's key useless.

The page behind the code, and the Android app if the page gets it, come over plain HTTP, because Safari accepts no certificate the Mac made itself. Everything after that is sealed with ChaCha20-Poly1305 under a key that is only in the scanned code (`desktop/src/web.rs`, `panel/web.js`). Someone who can change the Wi-Fi's traffic while the page loads could take that key or send another app, so use it only in a Wi-Fi you trust.

## Before publishing the website

The upload also makes the Android demo public (`downloads/LapControls.apk`), so do “Before sharing the Android app” below first.

The site is built for Cloudflare Pages: short addresses (`/connect`, not `/connect.html`) and a `_headers` file. `npm run serve` answers the same way. Each file can be at most 25 MiB there, and 1,000 files can be dragged in at once.

1. The address is `homepage` in `package.json`, now `https://lapcontrols.pages.dev`. After changing it, build again. The build then adds the sitemap, each page's main address and the picture for shared links. It says so as long as the address is missing.
2. In Cloudflare, open Workers & Pages, choose Create application, Get started, Drag and drop your files. Type the name, drag in the folder `dist/site`, and deploy. If the address differs from the one in `package.json`, correct it, build and upload again. Another host has to answer `/connect` with `connect.html`, and unknown addresses with `404.html`.
3. Add the address to Google Search Console and send it `sitemap.xml`.
4. When the computer apps can be downloaded, change the download section in `site/index.html` and take out the note above the guides (`guides` in `tools/build.mjs`).

## Before sharing the computer apps

Windows warns about programs without a paid signature; Linux doesn't mind. The Mac app is signed only for this Mac. Other Macs will block it until it's signed with an Apple Developer ID and checked by Apple (notarized).

## Before sharing the Android app

Run `tools/android-key.sh` once, in a terminal. It asks you to choose a password, makes the key and builds the app with it. The key lies in `~/Library/Application Support/LapControls Signing/android.p12`, outside this folder. Keep a copy of that file somewhere else and the password in a password manager: without them nobody can update the app anymore, because Android takes updates only with the same key.

From then on `tools/build-apk.sh` asks for the password. To only try something, `tools/build-apk.sh test` makes `dist/LapControls_test.apk` with this computer's test key.

Three things at Google decide whether a phone warns about the app:

- **Fraud protection** blocks an app from a browser, a chat or a file manager if it declares a notification listener, an accessibility service, `READ_SMS` or `RECEIVE_SMS` (“App blocked to protect your device”). Never add one of these four to `AndroidManifest.xml`. [Google's list](https://developers.google.com/android/play-protect/warning-dev-guidance)
- **Play Protect** asks to scan every file it has never seen. After each new build, install `dist/LapControls.apk` once from the Files app of a phone or the emulator and tap “Scan app”. In our test the question no longer came after that for the same file.
- **Developer verification** checks who made an app that doesn't come through `adb`. Google brings it to all countries during 2027. Register at android.google.com/developerconsole: a full account costs $25 once and needs an ID and proof of address, a limited one is free but only for 50 devices that you approve one by one. Then register this package with this key:
  - Package name: `app.lapcontrols`
  - SHA-256 fingerprint: `A2:39:73:A3:1E:42:BB:61:4D:82:3D:50:D7:1B:DB:26:64:B9:5D:4A:DB:FB:4D:6C:E5:66:A4:61:8A:6C:04:C2`


## Permissions while you build

macOS remembers permissions for later builds as long as they are signed with the same certificate. `tools/signing.sh` makes one that is used for LapControls only and lives in `~/Library/Application Support/LapControls Signing`; delete that folder to undo it. Without it, macOS asks again after each new build.
