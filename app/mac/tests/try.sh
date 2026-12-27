#!/bin/bash
# try.sh <app> <newer app>: installs thirdhand.app, updates it and goes back, on a hosted Mac only: it registers a launch
# agent and writes the permission to use other apps into macOS's own list. Both are signed here with one certificate that is
# made for it, so that the permission holds for both.
set -eu
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on GitHub's hosted machines" >&2; exit 1; }
w=$(mktemp -d); id=dev.purepoint.thirdhand app=/Applications/thirdhand.app; hand=$app/Contents/MacOS/thirdhand
kept="$HOME/Library/Application Support/thirdhand/$id/thirdhand.app"
fail() { echo "FAILED: $*" >&2; exit 1; }
# is <what> <what it is> <part it has to have>
is() { case $2 in *"$3"*) echo "ok  $1" ;; *) fail "$1: no \"$3\" in: $2" ;; esac; }
version() { plutil -extract CFBundleShortVersionString raw "$1/Contents/Info.plist"; }

# The certificate, and two apps signed with it.
printf '[req]\ndistinguished_name=d\nx509_extensions=x\nprompt=no\n[d]\nCN=thirdhand test\n[x]\nbasicConstraints=critical,CA:false\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=critical,codeSigning\n' > "$w/c.cnf"
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -config "$w/c.cnf" -keyout "$w/c.key" -out "$w/c.pem" 2> /dev/null
/usr/bin/openssl pkcs12 -export -inkey "$w/c.key" -in "$w/c.pem" -out "$w/c.p12" -passout pass:test
chain=$w/test.keychain-db
security create-keychain -p test "$chain"; security unlock-keychain -p test "$chain"; security set-keychain-settings "$chain"
security import "$w/c.p12" -k "$chain" -P test -T /usr/bin/codesign > /dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -k test "$chain" > /dev/null 2>&1
security list-keychains -d user -s "$chain" login.keychain-db
leaf=$(/usr/bin/openssl x509 -in "$w/c.pem" -outform der | shasum | cut -c1-40 | tr a-f A-F)
sign() { # <app>
  for each in "$1/Contents/Helpers/app-store.app" "$1"; do
    name=$(plutil -extract CFBundleIdentifier raw "$each/Contents/Info.plist")
    codesign -f -s "$leaf" -o runtime --timestamp=none -r "=designated => identifier \"$name\" and certificate leaf = H\"$leaf\"" "$each" 2> /dev/null
  done
  codesign --verify --deep --strict "$1"
}
pack() { mkdir -p "$w/$2"; ditto "$1" "$w/$2/thirdhand.app"; sign "$w/$2/thirdhand.app"; ditto -c -k --keepParent "$w/$2/thirdhand.app" "$w/$2.zip"; }
pack "$1" old; pack "$2" new
old=$(version "$1") new=$(version "$2")
# One that says it is newer still, and never answers.
ditto "$w/new/thirdhand.app" "$w/bad.app"
plutil -replace CFBundleShortVersionString -string 999.0.0 "$w/bad.app/Contents/Info.plist"
plutil -replace ProgramArguments.1 -string nonsense "$w/bad.app/Contents/Library/LaunchAgents/$id.plist"
pack "$w/bad.app" bad

ask() { # <seconds it may take>: what an agent hears when it looks at the apps
  { echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}'
    echo '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    echo '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"look","arguments":{}}}'; sleep "$1"; } | "$hand" mcp | grep '"id":2'
}
there() { # <version>: that one is there, whole, and answers
  is "$1 answers" "$("$hand" running)" "$1"; is "it is in the app" "$(version $app)" "$1"; codesign --verify --deep --strict $app
}

echo "== installing, on macOS $(sw_vers -productVersion)"
ditto "$w/old/thirdhand.app" $app
is "install" "$("$hand" install)" "claude mcp add"
there "$old"
is "without the permission nothing is tried" "$(ask 3)" "they turn on Third Hand"
"$hand" quit > /dev/null
csreq -r "=$(codesign -d -r- $app 2> /dev/null | sed -n 's/^#* *designated => //p')" -b "$w/req"
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, csreq, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$id', 0, 2, 4, 1, X'$(xxd -p "$w/req" | tr -d '\n')', 0, 'UNUSED', 0);"
sudo pkill -x tccd || true; sleep 1
is "with it, right after quitting" "$(ask 5)" com.apple.finder
# It has the permission now, and app-store in the same app has to run without it.
is "app-store" "$($app/Contents/Helpers/app-store.app/Contents/MacOS/app-store 2>&1)" "app-store check"

echo "== the stop key"
is "before" "$("$hand" status)" ready
osascript -e 'tell application "System Events" to key code 53 using {control down, option down}'; sleep 1
is "after" "$("$hand" status)" stopped
"$hand" quit > /dev/null; rm "$HOME/.thirdhand/stopped"

echo "== updating"
is "update" "$("$hand" update "$w/new.zip")" "$new is here, and $old is kept"
there "$new"; is "kept" "$(version "$kept")" "$old"
is "the permission holds" "$(ask 3)" com.apple.finder
is "not an older one" "$("$hand" update "$w/old.zip" 2>&1 || true)" "isn't newer"
is "back by itself" "$("$hand" update "$w/bad.zip" 2>&1 || true)" "went back to $new by itself"
there "$new"; is "the next agent is told" "$(ask 3)" "went back to $new by itself"

echo "== killed on the way"
fresh() {
  "$hand" quit > /dev/null; "$hand" unregister; rm -rf $app "$kept"
  ditto "$w/old/thirdhand.app" $app; "$hand" register; "$hand" running > /dev/null
}
for part in 1 2 3 4 5 6 7 8; do
  fresh
  "$hand" update "$w/new.zip" > /dev/null 2>&1 &
  sleep "$(printf 0.%03d $((part * 30)))"; kill -9 $! 2> /dev/null || true; wait $! 2> /dev/null || true
  sleep 0.3; there "$(version $app)"
done
"$hand" quit > /dev/null; "$hand" unregister; rm -rf $app
echo "all of it"
