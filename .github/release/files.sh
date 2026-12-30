#!/bin/sh
# files.sh <folder> <sum>: the folder has every file of a release and nothing else, and the Mac's zip is the one with this sum,
# which was signed. Then it writes SHA256SUMS. `thirdhand update` and `install.sh` fetch the Mac's zip by this name from the
# newest release, so no release goes out without it.
set -eu
cd "$1"
all="install.ps1 install.sh thirdhand-mac.zip thirdhand-windows-arm64.zip thirdhand-windows-x64.zip "
here=$(LC_ALL=C ls -A | tr '\n' ' ')
[ "$here" = "$all" ] || { echo "these aren't the files of a release: $here" >&2; exit 1; }
[ -z "$(find . ! -name . \( ! -type f -o -size 0 \))" ] || { echo "one of them is empty or isn't a file" >&2; exit 1; }
echo "$2  thirdhand-mac.zip" | shasum -a 256 -c - || { echo "the Mac's zip isn't the one that was signed" >&2; exit 1; }
sums=$(shasum -a 256 -- *)
echo "$sums" | tee SHA256SUMS
