#!/bin/bash
# words.sh <file>: gives the release this text. With its tag: a draft whose text alone is changed loses it.
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd); . "$d/release.sh"
gh api -X PATCH $R/releases/$ID -f tag_name=$TAG -F body=@"$1" --jq '"\(.tag_name) draft \(.draft)"'
