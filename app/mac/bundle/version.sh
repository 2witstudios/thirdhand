#!/bin/sh
# version.sh [tag]: `version=1.2.3`, from Cargo.toml. A tag has to be that version, as v1.2.3 or candidate-1.2.3-<number>.
set -eu
cd "$(dirname "$0")/../../.."
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)"$/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "no version like 1.2.3 in Cargo.toml" >&2; exit 1; }
case ${1:-v$version} in "v$version" | "candidate-$version-"[1-9] | "candidate-$version-"[1-9][0-9]) ;; *) echo "the tag is $1, and Cargo.toml says $version" >&2; exit 1 ;; esac
# What was signed as a version once passes as it for good, so the release and all its candidates are one and the same commit.
# 0.0.1 only proves the signing, and is never released.
if [ -n "${1:-}" ] && [ "$version" != 0.0.1 ]; then
  # A tag with a message is listed twice, and `^{}` has the commit. Each in a line of its own: if it can't look, this ends here.
  tags=$(git ls-remote --tags origin "candidate-$version-*" "v$version" "v$version^{}")
  here=$(git rev-parse HEAD)
  others=$(printf '%s\n' "$tags" | sed 's/\^{}$/ commit/' | awk 'NF { if ($3 != "" || !($2 in at)) at[$2] = $1 } END { for (tag in at) print at[tag] }' | grep -vx "$here" || true)
  [ -z "$others" ] || { echo "$version stands on another commit already, so this one needs a higher number" >&2; exit 1; }
fi
echo "version=$version"
