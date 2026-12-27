#!/bin/bash
# certificate.sh <app>: signs with the certificate in CERTIFICATE (a .p12 in base64), for this team only. The certificate is
# only in a keychain that this makes and removes.
set -euo pipefail
app=$1; here=$(cd "$(dirname "$0")" && pwd)
: "${CERTIFICATE:?}" "${CERTIFICATE_PASSWORD:?}" "${TEAM:?}" "${RUNNER_TEMP:?}"
umask 077
work=$(mktemp -d "$RUNNER_TEMP/sign.XXXXXX"); chain=$work/sign.keychain-db pass=$(openssl rand -hex 24)
trap 'security delete-keychain "$chain" 2>/dev/null || true; rm -rf "$work"' EXIT
printf %s "$CERTIFICATE" | base64 --decode > "$work/c.p12"
security create-keychain -p "$pass" "$chain"
security set-keychain-settings -lut 900 "$chain"
security unlock-keychain -p "$pass" "$chain"
security import "$work/c.p12" -P "$CERTIFICATE_PASSWORD" -x -T /usr/bin/codesign -f pkcs12 -k "$chain" > /dev/null
rm "$work/c.p12"
security set-key-partition-list -S apple-tool:,apple: -k "$pass" "$chain" > /dev/null
security list-keychains -d user -s "$chain" login.keychain-db
"$here/sign.sh" "$app" "Developer ID Application"
for program in "$app" "$app/Contents/Helpers/app-store.app"; do
  codesign -d --verbose=2 "$program" 2>&1 | grep -qx "TeamIdentifier=$TEAM" || { echo "signed by another team: $program" >&2; exit 1; }
done
