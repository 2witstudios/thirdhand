#!/bin/sh
# version.sh [tag]: `version=1.2.3`, from Cargo.toml. A tag has to be that version with a v in front.
set -eu
cd "$(dirname "$0")/../../.."
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)"$/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "no version like 1.2.3 in Cargo.toml" >&2; exit 1; }
[ -z "${1:-}" ] || [ "$1" = "v$version" ] || { echo "the tag is $1, and Cargo.toml says $version" >&2; exit 1; }
echo "version=$version"
