#!/bin/bash
# fill.sh <version> <commit> <run> <the digest of mac-unsigned that keep.sh wrote down>: PurePoint's signing file for one build, from the one for 0.3.1, beside it.
set -euo pipefail
v=$1 c=$2 r=$3 kept=$4 d=$(cd "$(dirname "$0")" && pwd) R=2witstudios/thirdhand
[ "$(gh api repos/$R/actions/runs/$r --jq '"\(.head_sha) \(.path) \(.event) \(.conclusion) \(.run_attempt)"')" = "$c .github/workflows/release.yml workflow_dispatch success 1" ] || { echo "not a green run by hand on it, at its first go" >&2; exit 1; }
a=$(gh api "repos/$R/actions/runs/$r/artifacts?name=mac-unsigned" --jq '.artifacts[]|"\(.id) \(.digest|ltrimstr("sha256:"))"')
[ "$(wc -l <<< "$a")" -eq 1 ]
[ "${a#* }" = "$kept" ] || { echo "the unsigned app there is another one than was kept" >&2; exit 1; }
old=(0.3.1 9820a745b4ce90dada04db9aba67ff63f369f16e 52667523441 18206112206 505c6f48cc517c713ebb3bf654f1ccba956db28bedaf05ffd9da6a3133290bf5)
new=("$v" "$c" "$r" "${a% *}" "${a#* }") f=$d/filled-$v.yml
sed -e "s/${old[0]//./\\.}/${new[0]}/g" -e "s/${old[1]}/${new[1]}/" -e "s/${old[2]}/${new[2]}/" -e "s/${old[3]}/${new[3]}/" -e "s/${old[4]}/${new[4]}/" "$d/filled31.yml" > "$f.new"
no() { echo "$1" >&2; rm "$f.new"; exit 1; }
for l in "  push: { tags: [\"sign-thirdhand-$v-1\"] }" "  COMMIT: $c" "  RUN: \"$r\"" "  ARTIFACT: \"${a% *}\"" "  SHA256: \"$kept\""; do
  [ "$(grep -cxF -- "$l" "$f.new")" = 1 ] || no "it doesn't say once: $l"
done
for o in "thirdhand-${old[0]}-" "${old[@]:1}"; do ! grep -qF -- "$o" "$f.new" || no "0.3.1's $o is still in it"; done
mv "$f.new" "$f"
diff "$d/filled31.yml" "$f" || true
