#!/bin/sh
# The first tests on a real account. Only the account's owner runs these, with an app that is only there for tests.
#
#   export KEY_FILE="$HOME/somewhere/AuthKey_X.p8" KEY_ID=X ISSUER_ID=… BUNDLE_ID=…
#   TEAM_ID=…          run.sh sign       a Mac with Xcode
#   LANGUAGE=en-US     run.sh pictures   any Mac
#   TEAM_ID=… BUILD=1  run.sh upload     a Mac with Xcode
#
# Each says what it will do, and waits for a yes that is typed. None submits anything. Only `upload` uploads.
#
# That yes keeps you from doing it by mistake. It doesn't stop an agent, which can open a terminal of its own and type
# it there, and whoever can read the key doesn't need this script. What protects your account is the key. So:
#   1. Do this while no agent runs on this Mac.
#   2. Make a key only for this, and keep its file out of every repository.
#   3. Delete the file and revoke the key afterwards: App Store Connect, Users and Access, Integrations.
# While it runs, the key is among the variables of the tool, which your other programs can read.
set -eu
fail() { echo "$1" >&2; exit 2; }
# These go into a brief and onto the screen. Any other sign could change what is done, or hide what is shown.
plain() (
  LC_ALL=C  # or a letter with an accent could count as one of these
  case $2 in
    "") fail "$1 is missing. See the top of $0" ;;
    *[!A-Za-z0-9.-]*) fail "$1 may only have letters, digits, dots and hyphens" ;;
  esac
)
here=$(cd "$(dirname "$0")" && pwd -P)
root=$(cd "$here/../../.." && pwd -P)
plain KEY_ID "${KEY_ID:-}"; plain ISSUER_ID "${ISSUER_ID:-}"; plain BUNDLE_ID "${BUNDLE_ID:-}"
plain TEAM_ID "${TEAM_ID-none}"; plain LANGUAGE "${LANGUAGE-none}"; plain BUILD "${BUILD-none}"
[ -r "${KEY_FILE:-}" ] || fail "KEY_FILE is missing or can't be read"
case $(cd "$(dirname "$KEY_FILE")" && pwd -P)/ in
  "$root"/*) fail "KEY_FILE is inside this repository, where one push could make it public. Move it out" ;;
esac

signs="Apple's developer website may get: the bundle ID $BUNDLE_ID, one development certificate, one
  distribution certificate that Apple keeps, and provisioning profiles for this app.
  This Mac's keychain gets the development certificate with its private key. While Xcode works, the key is also a
  file in this Mac's temporary folder. What Xcode builds stays in its own folder, Library/Developer/Xcode/DerivedData"
case ${1:-} in
  sign)
    plain TEAM_ID "${TEAM_ID:-}"
    asks="whether Xcode can sign for the store with an App Manager key and the certificate Apple keeps"
    changes="$signs.
  App Store Connect isn't changed, and no build is uploaded" ;;
  pictures)
    plain LANGUAGE "${LANGUAGE:-}"
    asks="whether the App Asset Library works as Apple describes it"
    changes="App Store Connect gets one plain picture in the asset library of $BUNDLE_ID, placed as the only large
  iPhone screenshot of its version 1.0 in $LANGUAGE. Pictures that are in that slot now are taken out of it.
  The version's page in $LANGUAGE is made if it isn't there. Version 1.0 must not be released yet; it is made if
  it isn't there. What was there before is written down on this Mac, in Library/Application Support/app-store/kept" ;;
  upload)
    plain TEAM_ID "${TEAM_ID:-}"
    case ${BUILD:-} in "" | *[!0-9]*) fail "BUILD has to be a number that no upload of this app had yet" ;; esac
    asks="whether Apple takes a build that this tool signed and sent"
    changes="$signs.
  App Store Connect gets one throwaway build, for good: number $BUILD of version 1.0 of $BUNDLE_ID for iPhone,
  an app that only shows the word Practice. A build can't be deleted there, only expired, and its number can't be
  used again. A TestFlight group of this app that takes every build gets this one too. Apple may write to the
  account by email. The build isn't put into a version of the app, and nothing is submitted for review.
  Use an app that is only there for tests. If Apple doesn't have it, or its version 1.0 is any further than being
  prepared, nothing is signed or sent. After the upload this waits for Apple, up to 45 minutes" ;;
  *) fail "usage: run.sh sign | pictures | upload. See the top of $0" ;;
esac
printf 'This finds out %s.\nWhat it does:\n  %s.\n' "$asks" "$changes"
[ -t 0 ] && [ -t 1 ] || fail "This has to be read, and the yes typed, in a terminal. Nothing was done."
echo "Do this with no agent running on this Mac, and delete the key's file and revoke the key afterwards."
printf 'Type yes to go on: '
read -r answer
[ "$answer" = yes ] || { echo "Nothing was done."; exit 0; }

key=$(cat "$KEY_FILE")
cd "$root"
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
  -e "s/%TEAM_ID%/${TEAM_ID:-}/" -e "s/%LANGUAGE%/${LANGUAGE:-}/" -e "s/%BUILD%/${BUILD:-1}/" \
  "$here/$brief.toml" > "$work/brief.toml"
# Only what is known to be harmless goes on. `status` only reads.
if [ "$1" = upload ]; then
  said=$(ASC_KEY=$key "$tool" status "$work/brief.toml") || :
  echo "$said"
  case $said in
    "$BUNDLE_ID 1.0: Apple has no such version" | "$BUNDLE_ID 1.0 build "*": version PREPARE_FOR_SUBMISSION, "*) ;;
    *) echo "That isn't an app to try this with. Nothing was signed or uploaded." >&2; exit 4 ;;
  esac
fi
code=0
for command in $commands; do
  ASC_KEY=$key "$tool" "$command" "$work/brief.toml" || { code=$?; break; }
done
# Xcode's words are worth more than ours when it fails.
if [ $code != 0 ]; then
  for log in "$work"/made/*/*.log; do
    [ -f "$log" ] || continue
    echo "Xcode's own words. They can name your team, your certificate and your folders: keep them to yourself."
    echo "== $log"; grep -i "error" "$log" | head -40 || :
  done
fi
echo "Ended with $code."
exit $code
