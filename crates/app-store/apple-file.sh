#!/bin/sh
# Runs the tests with every request and answer of the practice copy held against Apple's own API description.
# Apple's file has no licence that lets us pass it on, so it is fetched each time and never committed.
set -eu
cd "$(dirname "$0")"
page=https://developer.apple.com/sample-code/app-store-connect/app-store-connect-openapi-specification.zip
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
curl -sSfL --retry 3 "$page" -o "$dir/a.zip"
unzip -p "$dir/a.zip" '*.json' -x '__MACOSX/*' > "$dir/api.json"
echo "Apple's API $(head -c 2000 "$dir/api.json" | tr -d ' \n' | sed -n 's/.*"version":"\([0-9.]*\)".*/\1/p')"
APPLE_API_FILE="$dir/api.json" cargo test --quiet --locked -p asc -p app-store --lib --test practice
