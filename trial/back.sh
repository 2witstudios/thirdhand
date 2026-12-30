#!/bin/bash
# back.sh <version before>: it fails for everybody: back to a draft, and the one before has to be the latest again. Only on the lead's word.
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd); . "$d/release.sh"
gh api -X PATCH $R/releases/$ID -f tag_name=$TAG -F draft=true --jq '"\(.tag_name) draft \(.draft)"'
[ "$(gh api $R/releases/latest --jq .tag_name)" = "v$1" ] || gh api -X PATCH $R/releases/$(gh api $R/releases/tags/v$1 --jq .id) -f make_latest=true --jq .tag_name
curl -sI https://github.com/2witstudios/thirdhand/releases/latest | grep -i '^location'
