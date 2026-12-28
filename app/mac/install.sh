#!/bin/sh
# Puts Third Hand on this Mac:
#   curl -fsSL https://github.com/2witstudios/thirdhand/releases/latest/download/install.sh | sh
# First it looks whether we signed the app, Apple checked it, and nobody changed it since.
# It never asks for a password, and changes nothing if a check fails. An app that is there is left to `thirdhand update`.
set -eu

# Who signs the releases. Empty until there is one.
TEAM=
FROM=https://github.com/2witstudios/thirdhand/releases/latest/download/thirdhand-mac.zip
APP=/Applications/thirdhand.app

fail() { echo "Third Hand isn't installed: $*" >&2; exit 1; }

# All of it is in here, so that half a download does nothing.
install() {
  [ "$(/usr/bin/uname)" = Darwin ] || fail "this is for the Mac"
  system=$(/usr/bin/sw_vers -productVersion)
  [ "${system%%.*}" -ge 15 ] || fail "it needs macOS 15 or later, and this is $system"
  [ -n "$TEAM" ] || fail "there is no release yet"
  if [ -e "$APP" ] || [ -L "$APP" ]; then
    echo "Third Hand is here already. For the newest version: $APP/Contents/MacOS/thirdhand update"
    return
  fi
  # On the same disk as its place, so that it comes there whole.
  new=$(/usr/bin/mktemp -d "${APP%/*}/.thirdhand.XXXXXX" 2> /dev/null) ||
    fail "this account may not change ${APP%/*}. Run this again as an administrator of this Mac"
  trap '/bin/rm -rf "$new"' EXIT
  trap 'exit 1' HUP INT TERM
  echo "Downloading Third Hand..."
  /usr/bin/curl -fsSL --proto =https --max-time 300 -o "$new/zip" "$FROM" || fail "the download didn't work"
  /usr/bin/ditto -x -k "$new/zip" "$new" || fail "the download is broken"
  app=$new/thirdhand.app
  [ -z "$(/usr/bin/find "$app" -type l)" ] || fail "the download has a link in it"
  ours="anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$TEAM\" \
and identifier \"dev.purepoint.thirdhand\" and notarized"
  /usr/bin/codesign --verify --deep --strict --all-architectures -R="$ours" "$app" 2> /dev/null ||
    fail "the download isn't the app that we signed and Apple checked"
  # One whose app was removed can still run.
  "$app/Contents/MacOS/thirdhand" quit > "$new/said" || fail "another one still runs; end it and try again"
  /bin/mv "$app" "$APP"
  "$APP/Contents/MacOS/thirdhand" install > "$new/said" || fail "it is in ${APP%/*}, but macOS doesn't start it"
  echo "Third Hand is installed. Its window says what macOS needs you to allow."
  echo "To give it to Claude Code: $(/bin/cat "$new/said")"
  /usr/bin/open "$APP"
}

install
