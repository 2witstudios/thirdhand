#!/usr/bin/env bash
# Builds thirdhand wrong in four ways, side by side: each breaks one promise to the person, and the witness must notice.
# The apps end up in build/broken/<name>/thirdhand.app. Run ./build.sh first.
set -euo pipefail
cd "$(dirname "$0")/../../.."
one() {
  local at=build/broken/$1; rm -rf "$at"; mkdir -p "$at"
  cp -R Sources "$at/Sources"; patch -sd "$at" -p1 < "proof/witness/broken/$1.patch"
  cp -R build/thirdhand.app "$at/thirdhand.app"
  swiftc -O -swift-version 5 "$at"/Sources/*.swift -o "$at/thirdhand.app/Contents/MacOS/thirdhand"
  codesign --force --options runtime --sign "${SIGN_IDENTITY:--}" "$at/thirdhand.app"
}
jobs=()
for p in proof/witness/broken/*.patch; do one "$(basename "$p" .patch)" & jobs+=($!); done
for j in "${jobs[@]}"; do wait "$j"; done
