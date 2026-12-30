#!/bin/bash
# keep.sh <commit> <run> <new folder>: right after a green release run by hand, once: fetches both Windows zips and the unsigned Mac app and writes
# down their sums. The joint run, the laptop and the draft go by these. The run is never run again: that makes other files under the same number.
set -euo pipefail
c=$1 r=$2 to=$3 R=2witstudios/thirdhand
[ "$(gh api repos/$R/actions/runs/$r --jq '"\(.head_sha) \(.path) \(.event) \(.conclusion) \(.run_attempt)"')" = "$c .github/workflows/release.yml workflow_dispatch success 1" ] || { echo "not a green run by hand on it, at its first go" >&2; exit 1; }
mkdir "$to"
for name in release-windows-x64 release-windows-arm64 mac-unsigned; do
  a=$(gh api "repos/$R/actions/runs/$r/artifacts?name=$name" --jq '.artifacts[]|"\(.id) \(.digest|ltrimstr("sha256:")) \(.expires_at)"'); [ "$(grep -c . <<< "$a")" -eq 1 ]
  read -r id digest until <<< "$a"; mkdir "$to/$name"; gh api "repos/$R/actions/artifacts/$id/zip" > "$to/$name/artifact.zip"
  echo "$digest  $to/$name/artifact.zip" | shasum -a 256 -c - > /dev/null; unzip -q "$to/$name/artifact.zip" -d "$to/$name"
  echo "$name: artifact $id of run $r on $c, sum $digest, there until $until"
done | tee "$to/WHERE"
(cd "$to" && shasum -a 256 release-windows-*/thirdhand-windows-*.zip mac-unsigned/*.tar | tee SUMS); chmod -R a-w "$to"
