#!/bin/sh
# The first tests on a real account. Only the account's owner runs these, with a throwaway app, in a terminal.
#
#   KEY_FILE=AuthKey_X.p8 KEY_ID=X ISSUER_ID=… BUNDLE_ID=… TEAM_ID=…     run.sh sign       a Mac with Xcode
#   KEY_FILE=AuthKey_X.p8 KEY_ID=X ISSUER_ID=… BUNDLE_ID=… LANGUAGE=en-US run.sh pictures   any Mac
#   KEY_FILE=AuthKey_X.p8 KEY_ID=X ISSUER_ID=… BUNDLE_ID=… TEAM_ID=… BUILD=1   run.sh upload   a Mac with Xcode
#
# Each says what it will change, and waits for a yes that is typed. None submits anything. Only `upload` uploads.
#
# That yes doesn't stop an agent: it can open a terminal of its own and type it there. What stops one is the key. So the
# key's file stays where no agent on this Mac can read it, such as in a password manager or on a stick that isn't
# plugged in, until you run this yourself, and goes back there afterwards.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
for name in KEY_FILE KEY_ID ISSUER_ID BUNDLE_ID; do
  eval "[ -n \"\${$name:-}\" ]" || { echo "$name is missing. See the top of $0" >&2; exit 2; }
done
[ -r "$KEY_FILE" ] || { echo "KEY_FILE can't be read" >&2; exit 2; }
team() { : "${TEAM_ID:?ten characters, under Membership at developer.apple.com/account}"; }
signs="Apple's developer website may get: the bundle ID $BUNDLE_ID, one development certificate, one
  distribution certificate that Apple keeps, and provisioning profiles for this app.
  This Mac's keychain gets the development certificate with its private key"
case ${1:-} in
  sign)
    team
    asks="whether Xcode can sign for the store with an App Manager key and the certificate Apple keeps"
    changes="$signs.
  App Store Connect isn't changed, and no build is uploaded" ;;
  pictures)
    : "${LANGUAGE:?the app\'s main language, such as en-US}"
    asks="whether the App Asset Library works as Apple describes it"
    changes="App Store Connect gets one plain picture in the asset library of $BUNDLE_ID, placed as the only large
  iPhone screenshot of its version 1.0 in $LANGUAGE. Pictures that are in that slot now are taken out of it.
  The version's page in $LANGUAGE is made if it isn't there. Version 1.0 must not be released yet; it is made if
  it isn't there" ;;
  upload)
    team
    : "${BUILD:?a number that no upload of this app had yet}"
    case $BUILD in *[!0-9]*) echo "BUILD has to be a number" >&2; exit 2 ;; esac
    asks="whether Apple takes a build that this tool signed and sent"
    changes="$signs.
  App Store Connect gets one throwaway build, for good: number $BUILD of version 1.0 of $BUNDLE_ID for iPhone,
  an app that only shows the word Practice. A build can't be deleted there, only expired, and its number can't be
  used again. A TestFlight group of this app that takes every build gets this one too. Apple may write to the
  account by email. The build isn't put into a version of the app, and nothing is submitted for review.
  Use an app that is only there for tests. It has to be in App Store Connect already, with no version 1.0 released" ;;
  *) echo "usage: run.sh sign | pictures | upload. See the top of $0" >&2; exit 2 ;;
esac
printf 'This finds out %s.\nWhat it changes:\n  %s.\n' "$asks" "$changes"
[ -t 0 ] || { echo "The yes has to be typed in a terminal, by the account's owner. Nothing was done." >&2; exit 2; }
echo "An agent that can read the key's file could type the yes too. Put the file away again after this."
printf 'Type yes to go on: '
read -r answer
[ "$answer" = yes ] || { echo "Nothing was done."; exit 0; }

key=$(cat "$KEY_FILE")
cd "$here/../../.."
cargo build --quiet --locked -p app-store
tool=${CARGO_TARGET_DIR:-$PWD/target}/debug/app-store
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
brief=$1
if [ "$1" != pictures ]; then
  brief=sign
  app=$here/../tests/practice-app
  cp -R "$app/App" "$app/Notes.xcodeproj" "$work"
  project=Notes.xcodeproj/project.pbxproj
  sed "s/com\.example\.practice/$BUNDLE_ID/" "$app/$project" > "$work/$project"
  commands=build; [ "$1" = sign ] || commands="build upload"
else
  python3 - "$work/picture.png" <<'PY'
import struct, sys, zlib
w, h = 1290, 2796
part = lambda name, data: struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
rows = (b"\0" + b"\x20\x60\xa0" * w) * h
open(sys.argv[1], "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))
PY
  commands=fill
fi
sed -e "s/%BUNDLE_ID%/$BUNDLE_ID/" -e "s/%KEY_ID%/$KEY_ID/" -e "s/%ISSUER_ID%/$ISSUER_ID/" \
  -e "s/%TEAM_ID%/${TEAM_ID:-}/" -e "s/%LANGUAGE%/${LANGUAGE:-}/" \
  -e "s/%BUILD%/${BUILD:-1}/" "$here/$brief.toml" > "$work/brief.toml"
# Without the app at Apple a signed build is good for nothing. `status` only reads.
if [ "$1" = upload ]; then
  said=$(ASC_KEY=$key "$tool" status "$work/brief.toml") || :
  echo "$said"
  case $said in ""|*"not read"*) echo "Nothing was signed or uploaded." >&2; exit 4 ;; esac
fi
code=0
for command in $commands; do
  ASC_KEY=$key "$tool" "$command" "$work/brief.toml" || { code=$?; break; }
done
# Xcode's words are worth more than ours when it fails.
[ $code = 0 ] || for log in "$work"/made/*/*.log; do [ -f "$log" ] && { echo "== $log"; grep -i "error" "$log" | head -40; }; done
echo "Ended with $code."
exit $code
