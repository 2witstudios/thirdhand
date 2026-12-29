#!/bin/sh
# unpack.sh <archive> <new folder>: thirdhand.app from what the build job made, and nothing else. That job runs the code of
# everything we depend on, so its archive could hold anything: a script in the place of one of ours, or a link that leads out.
set -eu
archive=$1 to=$2
refuse() { echo "not unpacked: $*" >&2; exit 1; }
names=$(tar -tf "$archive") all=$(tar -tvf "$archive")
! printf '%s\n' "$names" | grep -vq '^thirdhand\.app/' || refuse "something beside thirdhand.app is in it"
! printf '%s\n' "$names" | grep -Eq '(^|/)\.\.(/|$)' || refuse "a name in it leads out"
! printf '%s\n' "$all" | grep -Eq '^[^d-]| link to ' || refuse "a link is in it, or something else that is no file"
mkdir "$to"
tar -C "$to" -xf "$archive"
# The same once more, by what is there now.
[ "$(ls -A "$to")" = thirdhand.app ] || refuse "something beside thirdhand.app came out"
[ -z "$(find "$to" ! -type d ! -type f)$(find "$to" -type f -links +1)" ] || refuse "a link came out"
xattr -cr "$to/thirdhand.app"
