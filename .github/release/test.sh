#!/bin/sh
# test.sh: which folders `files.sh` takes for a release.
set -eu
here=$(cd "$(dirname "$0")" && pwd) w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
all="install.ps1 install.sh thirdhand-mac.zip thirdhand-windows-arm64.zip thirdhand-windows-x64.zip"
try() { # <yes or no> <what is done to a good folder> <when>
  rm -rf "$w/files"; mkdir "$w/files"
  for f in $all; do echo "$f" > "$w/files/$f"; done
  signed=$(shasum -a 256 "$w/files/thirdhand-mac.zip" | cut -d' ' -f1)
  (cd "$w/files" && eval "$2")
  if "$here/files.sh" "$w/files" "$signed" > "$w/said" 2>&1; then came=yes; else came=no; fi
  [ "$came" = "$1" ] || { echo "FAILED: $3: $came, and $(cat "$w/said")" >&2; exit 1; }
  echo "ok  $3: $1"
}
try yes : "all of the files"
(cd "$w/files" && shasum -a 256 -c SHA256SUMS > /dev/null && [ "$(wc -l < SHA256SUMS)" -eq 5 ]) || { echo "FAILED: SHA256SUMS" >&2; exit 1; }
for f in $all; do try no "rm $f" "without $f"; done
try no "cp thirdhand-windows-x64.zip thirdhand-mac.zip" "with Windows's zip in the place of the Mac's"
try no "touch extra" "with one more file"
try no "touch .hidden" "with a hidden one"
try no ": > thirdhand-windows-x64.zip" "with an empty one"
try no "ln -sf install.sh thirdhand-windows-x64.zip" "with a link"
