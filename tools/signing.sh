#!/bin/bash
# Once per Mac: makes the certificate that signs LapControls, so that macOS knows each new build as the same app and keeps what was allowed.
# It lies in a keychain file of its own, apart from the login keychain. To undo it, delete the folder.
set -euo pipefail
umask 077
at="$HOME/Library/Application Support/LapControls Signing"
[ -e "$at" ] && { echo "already there: $at"; exit 0; }
work=$(mktemp -d); trap 'rm -rf "$work"; [ -e "$at/ready" ] || rm -rf "$at"' EXIT
mkdir -p "$at"
/usr/bin/openssl rand -hex 24 | tr -d '\n' > "$at/password"
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -keyout "$work/key" -out "$work/cert" -config <(printf '[req]\ndistinguished_name=n\nx509_extensions=x\nprompt=no\n[n]\nCN=LapControls local signing\n[x]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n') 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$work/key" -in "$work/cert" -out "$work/both.p12" -passout "file:$at/password"
k="$at/signing.keychain-db" pw=$(cat "$at/password")
security create-keychain -p "$pw" "$k"
security set-keychain-settings "$k" # stays open while it is used
security import "$work/both.p12" -k "$k" -P "$pw" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k "$pw" "$k" >/dev/null
touch "$at/ready"; echo "made: $at"
