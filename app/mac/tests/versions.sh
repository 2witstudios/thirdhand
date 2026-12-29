#!/bin/sh
# versions.sh: which tags `version.sh` lets through, in a repository made for it.
set -eu
here=$(cd "$(dirname "$0")/../../.." && pwd) w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
# Nothing of whoever runs this: not their name, their hooks nor their signing.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test
git init -q --bare "$w/far"; git init -q "$w/near"; cd "$w/near"; git remote add origin "$w/far"
mkdir -p app/mac/bundle; cp "$here/app/mac/bundle/version.sh" app/mac/bundle/
printf '[workspace.package]\nversion = "0.3.0"\n' > Cargo.toml; git add -A; git commit -qm one
try() { # <yes or no> <tag> <when>
  if app/mac/bundle/version.sh "$2" > "$w/said" 2>&1; then came=yes; else came=no; fi
  [ "$came" = "$1" ] || { echo "FAILED: $2 $3: $came, and $(cat "$w/said")" >&2; exit 1; }
  echo "ok  $2 $3: $1"
}
try yes candidate-0.3.0-1 "as the first"
try no v0.3.1 "though Cargo.toml says 0.3.0"
git tag candidate-0.3.0-1; git tag -a -m x candidate-0.3.0-2; git push -q origin --tags
try yes v0.3.0 "on the commit of its candidates"
git commit -q --allow-empty -m two
try no v0.3.0 "on another commit than its candidates"
git push -q origin :candidate-0.3.0-1
try no candidate-0.3.0-3 "beside one with a message on another commit"
git push -q origin :candidate-0.3.0-2; try yes candidate-0.3.0-3 "once there is none"
git tag -a -m x v0.3.0 HEAD~1; git push -q origin v0.3.0
try no candidate-0.3.0-3 "after the release on another commit"
git checkout -q HEAD~1; try yes candidate-0.3.0-3 "on the commit of the release"
git remote set-url origin "$w/nowhere"
try no candidate-0.3.0-3 "if it can't be looked"
sed -i.was s/0.3.0/0.0.1/ Cargo.toml; try yes candidate-0.0.1-9 "which only proves the signing"
