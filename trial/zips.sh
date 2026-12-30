#!/bin/bash
# zips.sh <version> <commit> <run>: the Windows zips of a green release run by hand, with their sums: what the joint run, the laptop and the draft take.
set -euo pipefail
v=$1 c=$2 r=$3 R=2witstudios/thirdhand; w=$(mktemp -d)
[ "$(gh api repos/$R/actions/runs/$r --jq '"\(.head_sha) \(.path) \(.event) \(.conclusion)"')" = "$c .github/workflows/release.yml workflow_dispatch success" ] || { echo "not a green run by hand on it" >&2; exit 1; }
for chip in x64 arm64; do
  a=$(gh api "repos/$R/actions/runs/$r/artifacts?name=release-windows-$chip" --jq '.artifacts[]|"\(.id) \(.digest|ltrimstr("sha256:")) \(.expires_at)"'); [ "$(grep -c . <<< "$a")" -eq 1 ]
  read -r id digest until <<< "$a"; gh api "repos/$R/actions/artifacts/$id/zip" > "$w/$chip.zip"
  echo "$digest  $w/$chip.zip" | shasum -a 256 -c - > /dev/null; mkdir "$w/$chip"; unzip -q "$w/$chip.zip" -d "$w/$chip"
  echo "$(shasum -a 256 "$w/$chip/thirdhand-windows-$chip.zip" | cut -d' ' -f1)  thirdhand-windows-$chip.zip  (artifact $id of run $r, there until $until)"
done
