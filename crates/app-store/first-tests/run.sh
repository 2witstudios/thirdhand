#!/bin/sh
# The first tests on a real account. Only the account's owner runs these, with a throwaway app, in a terminal.
#
#   KEY_FILE=AuthKey_X.p8 KEY_ID=X ISSUER_ID=… BUNDLE_ID=… TEAM_ID=…     run.sh sign       a Mac with Xcode
#   KEY_FILE=AuthKey_X.p8 KEY_ID=X ISSUER_ID=… BUNDLE_ID=… LANGUAGE=en-US run.sh pictures   any Mac
#
# Each says what it will change and asks first. Neither uploads a build nor submits anything.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
for name in KEY_FILE KEY_ID ISSUER_ID BUNDLE_ID; do
  eval "[ -n \"\${$name:-}\" ]" || { echo "$name is missing. See the top of $0" >&2; exit 2; }
done
[ -r "$KEY_FILE" ] || { echo "KEY_FILE can't be read" >&2; exit 2; }
key=$(cat "$KEY_FILE")

case ${1:-} in
  sign)
    : "${TEAM_ID:?ten characters, under Membership at developer.apple.com/account}"
    asks="whether Xcode can sign for the store with an App Manager key and the certificate Apple keeps"
    changes="Apple's developer website may get: the bundle ID $BUNDLE_ID, one development certificate, one
  distribution certificate that Apple keeps, and provisioning profiles for this app.
  This Mac's keychain gets the development certificate with its private key.
  App Store Connect isn't changed, and no build is uploaded" ;;
  pictures)
    : "${LANGUAGE:?the app\'s main language, such as en-US}"
    asks="whether the App Asset Library works as Apple describes it"
    changes="App Store Connect gets one plain picture in the asset library of $BUNDLE_ID, placed as the only large
  iPhone screenshot of its version 1.0 in $LANGUAGE. Pictures that are in that slot now are taken out of it.
  The version's page in $LANGUAGE is made if it isn't there. Version 1.0 must not be released yet; it is made if
  it isn't there" ;;
  *) echo "usage: run.sh sign | pictures. See the top of $0" >&2; exit 2 ;;
esac
printf 'This finds out %s.\nWhat it changes:\n  %s.\nType yes to go on: ' "$asks" "$changes"
read -r answer
[ "$answer" = yes ] || { echo "Nothing was done."; exit 0; }

cd "$here/../../.."
cargo build --quiet --locked -p app-store
tool=${CARGO_TARGET_DIR:-$PWD/target}/debug/app-store
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
if [ "$1" = sign ]; then
  cp -R "$here/../tests/practice-app/App" "$here/../tests/practice-app/Notes.xcodeproj" "$work"
  sed -i '' "s/com\.example\.practice/$BUNDLE_ID/" "$work/Notes.xcodeproj/project.pbxproj"
  command=build
else
  python3 - "$work/picture.png" <<'PY'
import struct, sys, zlib
w, h = 1290, 2796
part = lambda name, data: struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
rows = (b"\0" + b"\x20\x60\xa0" * w) * h
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))
PY
  command=fill
fi
sed -e "s/%BUNDLE_ID%/$BUNDLE_ID/" -e "s/%KEY_ID%/$KEY_ID/" -e "s/%ISSUER_ID%/$ISSUER_ID/" \
  -e "s/%TEAM_ID%/${TEAM_ID:-}/" -e "s/%LANGUAGE%/${LANGUAGE:-}/" "$here/$1.toml" > "$work/brief.toml"
code=0
ASC_KEY=$key "$tool" "$command" "$work/brief.toml" || code=$?
# Xcode's words are worth more than ours when it fails.
[ $code = 0 ] || for log in "$work"/made/*/*.log; do [ -f "$log" ] && { echo "== $log"; grep -i "error" "$log" | head -40; }; done
echo "Ended with $code."
exit $code
