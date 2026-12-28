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

# Whether we signed this app, Apple checked it, and nobody changed it since.
ours() {
  /usr/bin/codesign --verify --deep --strict --all-architectures -R="anchor apple generic \
and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
and certificate leaf[subject.OU] = \"$TEAM\" and identifier \"dev.purepoint.thirdhand\" and notarized" "$1" 2> /dev/null
}

# All of it is in here, so that half a download does nothing.
install() {
  [ "$(/usr/bin/uname)" = Darwin ] || fail "this is for the Mac"
  system=$(/usr/bin/sw_vers -productVersion)
  [ "${system%%.*}" -ge 15 ] || fail "it needs macOS 15 or later, and this is $system"
  [ -n "$TEAM" ] || fail "there is no release yet"
  # It would be root's, and not of the one who sits here.
  [ "$(/usr/bin/id -u)" != 0 ] || fail "run this again without sudo"
  if [ -e "$APP" ] || [ -L "$APP" ]; then
    { [ ! -L "$APP" ] && ours "$APP"; } ||
      fail "what is at $APP isn't the app that we signed, or it was changed. Move it away and run this again"
    echo "Third Hand is here already. For the newest version: $APP/Contents/MacOS/thirdhand update"
    return
  fi
  # On the same disk as its place, so that it comes there whole.
  new=$(/usr/bin/mktemp -d "${APP%/*}/.thirdhand.XXXXXX" 2> /dev/null) ||
    fail "this account may not change ${APP%/*}. Run this again from an administrator's account, without sudo"
  trap '/bin/rm -rf "$new"' EXIT
  trap 'exit 1' HUP INT TERM
  echo "Downloading Third Hand..."
  /usr/bin/curl -q -fsSL --proto =https --max-time 300 -o "$new/zip" "$FROM" || fail "the download didn't work"
  # In a folder of its own, so that nothing in it takes the place of a file that is written here.
  /usr/bin/ditto -x -k "$new/zip" "$new/in" || fail "the download is broken"
  app=$new/in/thirdhand.app
  [ "$(/bin/ls -A "$new/in")" = thirdhand.app ] || fail "the download has something else in it"
  [ -z "$(/usr/bin/find "$app" -type l)" ] || fail "the download has a link in it"
  ours "$app" || fail "the download isn't the app that we signed and Apple checked"
  # One whose app was removed can still run.
  "$app/Contents/MacOS/thirdhand" quit > "$new/said" || fail "another one still runs; end it and try again"
  # Something can have come there since. It stays as it was, and nothing in it is started.
  came="something else came to $APP meanwhile"
  { [ ! -e "$APP" ] && [ ! -L "$APP" ]; } || fail "$came"
  /bin/mv -h "$app" "$APP" || fail "it can't be put at $APP"
  # Into a folder that came just then.
  if [ -e "$APP/thirdhand.app" ]; then /bin/rm -rf "$APP/thirdhand.app"; fail "$came"; fi
  ours "$APP" || fail "$came"
  "$APP/Contents/MacOS/thirdhand" install > "$new/said" || fail "it is in ${APP%/*}, but macOS doesn't start it.
Allow it in System Settings, General, Login Items. Then open Third Hand"
  echo "Third Hand is installed. Its window says what macOS needs you to allow."
  echo "To give it to Claude Code: $(/bin/cat "$new/said")"
  /usr/bin/open "$APP" || echo "It didn't open. Open it from ${APP%/*}."
}

install
