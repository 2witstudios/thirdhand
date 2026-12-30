#!/bin/bash
# publish.sh: makes the draft public and the latest, if it still is what was read. Only on the lead's word and ag-odo1xxdu's yes.
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd); . "$d/release.sh"; "$d/still.sh"
[ "$(gh api $R/releases/$ID --jq .draft)" = true ] || { echo "it isn't a draft" >&2; exit 1; }
gh api -X PATCH $R/releases/$ID -f tag_name=$TAG -F draft=false -F prerelease=false -f make_latest=true --jq '"\(.html_url) draft \(.draft) at \(.published_at)"'
[ "$(gh api $R/releases/latest --jq '"\(.id) \(.tag_name)"')" = "$ID $TAG" ] && echo "ok  latest"
"$d/still.sh"
