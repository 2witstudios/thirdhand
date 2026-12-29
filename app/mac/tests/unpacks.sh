#!/bin/sh
# unpacks.sh: no archive of the build job's can put anything in the place of our own scripts, which run next with the
# certificate. Works in a folder of its own and changes nothing else.
set -eu
here=$(cd "$(dirname "$0")/../../.." && pwd) w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
fail() { echo "FAILED: $*" >&2; exit 1; }
script=app/mac/bundle/certificate.sh

# As in the signing job: a checkout, and beside it what was fetched.
fresh() { rm -rf "$w/at"; mkdir -p "$w/at/out/thirdhand.app/Contents" "$w/at/in" "$w/at/checkout/app/mac"; cp -R "$here/app/mac/bundle" "$w/at/checkout/app/mac/"; echo program > "$w/at/out/thirdhand.app/Contents/thirdhand"; }
# unpacks <what>: the one in the checkout, from there.
unpacks() { (cd "$w/at/checkout" && app/mac/bundle/unpack.sh ../in/thirdhand.tar ../app) > "$w/said" 2>&1; }
ours() { cmp -s "$here/$script" "$w/at/checkout/$script"; }
refused() { # <what> <why>
  if unpacks; then fail "$1 was unpacked"; fi
  grep -q "$2" "$w/said" || fail "$1: $(cat "$w/said")"
  ours || fail "$1 took the place of our script"
  echo "ok  $1 is refused"
}

fresh; tar -C "$w/at/out" -cf "$w/at/in/thirdhand.tar" thirdhand.app
unpacks || fail "an ordinary one: $(cat "$w/said")"
cmp "$w/at/out/thirdhand.app/Contents/thirdhand" "$w/at/app/thirdhand.app/Contents/thirdhand"; ours; echo "ok  an ordinary one is unpacked"

fresh; mkdir -p "$w/at/out/app/mac/bundle"; echo "echo planted" > "$w/at/out/$script"
tar -C "$w/at/out" -cf "$w/at/in/thirdhand.tar" thirdhand.app app
refused "a script of the same name beside the app" "beside thirdhand.app"
# What it is there for: the way it was done before lets it through.
(cd "$w/at/checkout" && tar -xf ../in/thirdhand.tar); ! ours || fail "the planted archive plants nothing, so this shows nothing"

fresh
python3 -I - "$w/at/in/thirdhand.tar" ../checkout/$script <<'P'
import io, sys, tarfile
with tarfile.open(sys.argv[1], "w") as tar:
    one = tarfile.TarInfo("thirdhand.app/../" + sys.argv[2]); one.size = 13
    tar.addfile(one, io.BytesIO(b"echo planted\n"))
P
refused "a name that leads out of the folder" "leads out"

fresh; ln -s ../../checkout/app "$w/at/out/thirdhand.app/Contents/app"
tar -C "$w/at/out" -cf "$w/at/in/thirdhand.tar" thirdhand.app
refused "a link" "a link is in it"

fresh; ln "$w/at/out/thirdhand.app/Contents/thirdhand" "$w/at/out/thirdhand.app/Contents/twice"
tar -C "$w/at/out" -cf "$w/at/in/thirdhand.tar" thirdhand.app
refused "a second name for one file" "a link is in it"

# And the job that has the secrets does it like that. Nothing from the build job comes into the checkout there.
job=$(sed -n '/^  mac-sign:/,/^  [a-z]*:$/p' "$here/.github/workflows/release.yml")
printf '%s\n' "$job" | grep -q 'app/mac/bundle/unpack.sh' || fail "the signing job doesn't use unpack.sh"
! printf '%s\n' "$job" | grep -Eq 'tar +-?[a-zA-Z]*x' || fail "the signing job unpacks something by itself"
printf '%s\n' "$job" | grep -A1 download-artifact | grep -q 'path: "\${{ runner.temp }}/' || fail "the signing job fetches into the checkout"
echo "ok  the signing job"
