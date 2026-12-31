#!/bin/bash
# FROM=1.2.2 VERSION=1.2.3 update.sh [zip]: only on a hosted Mac. Installs the public release with the line from its notes, which has to be FROM,
# and updates it to VERSION: from the zip, or as anybody does it, with nothing named. The app stays signed by us and answers.
set -euo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on GitHub's hosted machines" >&2; exit 1; }
from=${FROM:?} to=${VERSION:?} zip=${1:-} hand=/Applications/thirdhand.app/Contents/MacOS/thirdhand
fail() { echo "FAILED: $*" >&2; exit 1; }
is() { case $2 in *"$3"*) echo "ok  $1" ;; *) fail "$1: no \"$3\" in: $2" ;; esac; }
echo "== macOS $(sw_vers -productVersion), $(uname -m)"
if [ -n "${OLD:-}" ]; then
  # Once <to> is the newest, <from> comes from its own release.
  curl -fsSL -o "$RUNNER_TEMP/old.zip" "https://github.com/2witstudios/thirdhand/releases/download/v$from/thirdhand-mac.zip"
  ditto -x -k "$RUNNER_TEMP/old.zip" /Applications; "$hand" install > /dev/null
else is "the install line" "$(curl -fsSL https://github.com/2witstudios/thirdhand/releases/latest/download/install.sh | sh 2>&1)" "claude mcp add"; fi
is "it is $from" "$("$hand" running)" "$from"
if [ -n "$zip" ]; then said=$("$hand" update "$zip" 2>&1) || fail "update: $said"; else said=$("$hand" update 2>&1) || fail "update: $said"; fi
is "update" "$said" "thirdhand $to is here, and $from is kept"
is "it is $to" "$("$hand" running)" "$to"
is "macOS's verdict" "$(spctl --assess --type execute --verbose=2 /Applications/thirdhand.app 2>&1)" "source=Notarized Developer ID"
if said=$("$hand" update ${zip:+"$zip"} 2>&1); then fail "it took the same version once more: $said"; else echo "ok  not a second time: $said"; fi
is "quit" "$("$hand" quit)" ended
echo "all of it"
