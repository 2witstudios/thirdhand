#!/bin/bash
# draft.sh <tag> <commit> <run> <signed zip> <its sum> <notes>: drafts a release whose Mac app was signed in another repository.
# <run> is release.yml, started by hand on this very commit: the zips for Windows are from it. Publishes nothing: a person does.
set -euo pipefail
tag=$1 commit=$2 run=$3 zip=$4 sum=$5 notes=$6 R=2witstudios/thirdhand
fail() { echo "FAILED: $*" >&2; exit 1; }
is() { [ "$2" = "$3" ] || fail "$1 is $2, not $3"; echo "ok  $1: $2"; }
here=$(cd "$(dirname "$0")" && pwd) w=$(mktemp -d); mkdir "$w/files" "$w/back"
is "the tag" "$(gh api "repos/$R/git/ref/tags/$tag" --jq '.object|"\(.type) \(.sha)"')" "commit $commit"
is "the run" "$(gh api "repos/$R/actions/runs/$run" --jq '"\(.head_sha) \(.path) \(.event) \(.conclusion)"')" "$commit .github/workflows/release.yml workflow_dispatch success"
# By itself, so that no answer isn't taken for none.
there=$(gh api "repos/$R/releases?per_page=100" --jq '.[].tag_name')
if grep -qx "$tag" <<< "$there"; then fail "there is a release or a draft for $tag already"; fi
for chip in x64 arm64; do
  name=release-windows-$chip
  found=$(gh api "repos/$R/actions/runs/$run/artifacts?name=$name" --jq '.artifacts[]|"\(.id) \(.digest)"')
  [ "$(grep -c . <<< "$found")" = 1 ] || fail "not one $name in the run: $found"
  gh api "repos/$R/actions/artifacts/${found% *}/zip" > "$w/$name.zip"
  is "$name" "sha256:$(shasum -a 256 "$w/$name.zip" | cut -d' ' -f1)" "${found#* }"
  is "what is in it" "$(unzip -Z1 "$w/$name.zip")" "thirdhand-windows-$chip.zip"
  unzip -q "$w/$name.zip" -d "$w/files"
done
cp "$zip" "$w/files/thirdhand-mac.zip"
for script in app/mac/install.sh app/windows/install.ps1; do
  gh api -H "Accept: application/vnd.github.raw" "repos/$R/contents/$script?ref=$commit" > "$w/files/${script##*/}"
done
gh api -H "Accept: application/vnd.github.raw" "repos/$R/contents/app/windows/src/callers.rs?ref=$commit" > "$w/callers.rs"
python3 "$here/since.py" "$w/callers.rs"
"$here/files.sh" "$w/files" "$sum"
gh release create "$tag" "$w"/files/* -R "$R" --draft --verify-tag --title "Third Hand ${tag#v}" --notes-file "$notes"
# As it lies there now.
number=$(gh api "repos/$R/releases?per_page=100" --jq ".[]|select(.tag_name==\"$tag\")|.id")
is "the release" "$(gh api "repos/$R/releases/$number" --jq '"draft \(.draft), only for a trial \(.prerelease)"')" "draft true, only for a trial false"
files=$(gh api "repos/$R/releases/$number/assets" --jq '.[]|"\(.id) \(.name)"')
while read -r id name; do gh api -H "Accept: application/octet-stream" "repos/$R/releases/assets/$id" < /dev/null > "$w/back/$name"; done <<< "$files"
diff -r "$w/files" "$w/back" || fail "what lies there isn't what was sent"
echo "the draft is release $number, and every file there is the one that was sent"
