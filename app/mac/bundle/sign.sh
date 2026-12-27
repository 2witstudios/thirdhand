#!/bin/sh
# sign.sh <app> <identity>: signs what `build.sh` made, from the inside out, and looks whether it holds.
# The identity "-" signs for nobody, for tests. Runs none of our code, since the certificate is in reach.
set -eu
app=$1 who=$2
id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")
stamp=--timestamp; [ "$who" != - ] || stamp=--timestamp=none
# No entitlements: none is needed, and some would let other programs inside.
sign() { codesign --force --sign "$who" --options runtime $stamp "$@"; }
sign --identifier "$id.app-store" "$app/Contents/MacOS/app-store"
sign "$app"

codesign --verify --deep --strict --all-architectures "$app"
for program in "$app"/Contents/MacOS/*; do
  said=$(codesign -d --verbose=2 "$program" 2>&1)
  case $said in *runtime*) ;; *) echo "without the hardened runtime: $program" >&2; exit 1 ;; esac
  [ "$who" = - ] || case $said in
    *"Authority=Developer ID Application"*Timestamp=*) ;; *) echo "not signed for release: $program" >&2; exit 1 ;;
  esac
done
