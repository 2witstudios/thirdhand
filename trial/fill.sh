#!/bin/bash
# fill.sh <version> <commit> <run>: PurePoint's signing file for one build, from the one for 0.3.1, beside it.
set -euo pipefail
v=$1 c=$2 r=$3 d=$(cd "$(dirname "$0")" && pwd) R=2witstudios/thirdhand
[ "$(gh api repos/$R/actions/runs/$r --jq '"\(.head_sha) \(.path) \(.event) \(.conclusion)"')" = "$c .github/workflows/release.yml workflow_dispatch success" ] || { echo "not a green run by hand on it" >&2; exit 1; }
a=$(gh api "repos/$R/actions/runs/$r/artifacts?name=mac-unsigned" --jq '.artifacts[]|"\(.id) \(.digest|ltrimstr("sha256:"))"')
[ "$(wc -l <<< "$a")" -eq 1 ]
sed -e "s/0\.3\.1/$v/g" -e "s/9820a745b4ce90dada04db9aba67ff63f369f16e/$c/" -e "s/52667523441/$r/" -e "s/18206112206/${a% *}/" -e "s/505c6f48cc517c713ebb3bf654f1ccba956db28bedaf05ffd9da6a3133290bf5/${a#* }/" "$d/filled31.yml" > "$d/filled-$v.yml"
diff "$d/filled31.yml" "$d/filled-$v.yml" || true
