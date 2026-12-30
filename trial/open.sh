#!/bin/bash
# VERSION=1.2.3 open.sh <signed zip>: only on a hosted Mac. The signed app as somebody gets it: judged by macOS, installed by install.sh, opened.
# Only the download in install.sh is replaced, since nothing is released yet.
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on GitHub's hosted machines" >&2; exit 1; }
zip=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); w=$(mktemp -d); app=/Applications/thirdhand.app hand=/Applications/thirdhand.app/Contents/MacOS/thirdhand
fail() { echo "FAILED: $*" >&2; exit 1; }
is() { case $2 in *"$3"*) echo "ok  $1" ;; *) fail "$1: no \"$3\" in: $2" ;; esac; }
echo "== macOS $(sw_vers -productVersion), $(uname -m)"
spctl --status || true
# As from a browser: macOS judges what has this mark most strictly.
mkdir "$w/got"; ditto -x -k "$zip" "$w/got"
xattr -rw com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$w/got/thirdhand.app"
is "macOS's verdict" "$(spctl --assess --type execute --verbose=2 "$w/got/thirdhand.app" 2>&1)" "source=Notarized Developer ID"
is "Apple's answer is in it" "$(xcrun stapler validate "$w/got/thirdhand.app" 2>&1)" "worked"
sed "s#/usr/bin/curl .* \"\$FROM\"#/bin/cp '$zip' \"\$new/zip\"#" app/mac/install.sh > "$w/install.sh"
[ "$(diff app/mac/install.sh "$w/install.sh" | grep -c '^>')" = 1 ] || fail "not just the download was replaced"
is "install.sh" "$(sh "$w/install.sh" 2>&1)" "claude mcp add"
is "it answers" "$("$hand" running)" "${VERSION:?}"
is "without the permission" "$("$hand" status)" "doesn't let it use any app yet"
is "app-store" "$($app/Contents/Helpers/app-store.app/Contents/MacOS/app-store 2>&1)" "app-store check"
# The permission, as try.sh gives it: a hosted Mac is thrown away.
id=dev.purepoint.thirdhand
"$hand" quit > /dev/null
csreq -r "=$(codesign -d -r- $app 2> /dev/null | sed -n 's/^#* *designated => //p')" -b "$w/req"
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, csreq, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$id', 0, 2, 4, 1, X'$(xxd -p "$w/req" | tr -d '\n')', 0, 'UNUSED', 0);"
sudo pkill -x tccd || true; sleep 1
is "with the permission" "$("$hand" status)" "lets it use every app"
cat > "$w/windows.swift" <<'SWIFT'
import CoreGraphics
let all = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] ?? []
print(all.filter { $0["kCGWindowOwnerPID"] as? Int == Int(CommandLine.arguments[1]) }.count)
SWIFT
swiftc -o "$w/windows" "$w/windows.swift"
open $app; n=0
for _ in $(seq 24); do
  n=$("$w/windows" "$(launchctl print "gui/$(id -u)/$id" | sed -n 's/^[[:space:]]*pid = //p')" || true)
  [ "$n" != 1 ] || break; sleep 0.25
done
screencapture -x "$RUNNER_TEMP/opened.png"
is "its window once it is opened" "$n" 1
is "quit" "$("$hand" quit)" ended
echo "all of it"
