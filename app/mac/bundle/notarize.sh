#!/bin/bash
# notarize.sh <app> <zip>: has Apple check the signed app, puts Apple's answer into it, and packs it.
set -euo pipefail
app=$1 zip=$2
: "${APPLE_ID:?}" "${APPLE_APP_PASSWORD:?}" "${TEAM:?}"
ditto -c -k --keepParent "$app" "$zip"
as=(--apple-id "$APPLE_ID" --password "$APPLE_APP_PASSWORD" --team-id "$TEAM")
said=$(xcrun notarytool submit "$zip" "${as[@]}" --wait --timeout 30m --output-format json)
number=$(plutil -extract id raw - <<< "$said") status=$(plutil -extract status raw - <<< "$said")
if [ "$status" != Accepted ]; then
  echo "Apple says: $status" >&2; xcrun notarytool log "$number" "${as[@]}" >&2; exit 1
fi
# Apple's answer goes into the app, not into a zip, so that it is packed again.
xcrun stapler staple "$app"; xcrun stapler validate "$app"
# As macOS will judge it on somebody's Mac.
spctl --assess --type execute --verbose=2 "$app"
rm "$zip"; ditto -c -k --keepParent "$app" "$zip"
