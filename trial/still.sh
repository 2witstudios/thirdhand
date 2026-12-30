#!/bin/bash
# still.sh: whether the release is exactly what was read: files as SHA256SUMS has them, the zips of the run, the Mac's signed zip, text, tag, one only.
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd); . "$d/release.sh"; bad=0
is() { if [ "$2" = "$3" ]; then echo "ok  $1"; else echo "WRONG $1: $2, not $3" >&2; bad=1; fi; }
r=$(gh api $R/releases/$ID); of() { jq -r --arg n "$1" '.assets[]|select(.name==$n)|.digest|ltrimstr("sha256:")' <<< "$r"; }
is "six files" "$(jq -r '.assets[].name' <<< "$r" | sort | tr '\n' ' ')" "$(printf '%s\n' SHA256SUMS install.ps1 install.sh thirdhand-mac.zip thirdhand-windows-arm64.zip thirdhand-windows-x64.zip | sort | tr '\n' ' ')"
is "the Mac's zip" "$(of thirdhand-mac.zip)" "$MAC_SUM"
while read -r sum name _; do is "$name is the run's own" "$(of "$name")" "$sum"; done <<< "$("$d/zips.sh" "$VERSION" "$COMMIT" "$RUN")"
for s in app/mac/install.sh app/windows/install.ps1; do is "${s##*/}" "$(of "${s##*/}")" "$(gh api -H "Accept: application/vnd.github.raw" "$R/contents/$s?ref=$COMMIT" | shasum -a 256 | cut -d' ' -f1)"; done
is "the text that was read" "$(shasum -a 256 "$d/$NOTES" | cut -d' ' -f1)" "$NOTES_SUM"
is "the text" "$(jq -r .body <<< "$r" | tr -d '\r')" "$(cat "$d/$NOTES")"
is "the tag" "$(gh api $R/git/ref/tags/$TAG --jq '"\(.object.type) \(.object.sha)"')" "commit $COMMIT"
is "one release, and this one" "$(gh api "$R/releases?per_page=100" --jq "[.[]|select(.tag_name==\"$TAG\")|.id]|join(\" \")")" "$ID"
jq -r '"draft \(.draft), only for a trial \(.prerelease), latest is '"$(gh api $R/releases/latest --jq .tag_name)"'"' <<< "$r"; exit $bad
