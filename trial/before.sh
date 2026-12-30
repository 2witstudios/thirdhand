#!/bin/bash
# before.sh <commit> <version> <PurePoint's version>: what has to be so before release.yml is started by hand. Run it in a checkout of the commit.
set -euo pipefail
c=$1 v=$2 p=$3; bad=0; no() { echo "NO  $*" >&2; bad=1; }
[ "$(git rev-parse HEAD)" = "$c" ] && git diff --quiet HEAD || no "this isn't a clean checkout of it"
grep -qx "version = \"$v\"" Cargo.toml || no "Cargo.toml has another version"
! git log -1 --format=%B | grep -qiE '\[(skip ci|ci skip|no ci|skip actions|actions skip)\]' || no "its message skips CI, and so the tag's run"
python3 .github/release/since.py app/windows/src/callers.rs || no "since.py"
grep -qF "const SINCE: Option<Version> = Some([${p//./, }]);" app/windows/src/callers.rs || no "Windows trusts another PurePoint than $p, or none"
grep -nE '^const SINCE' app/windows/src/callers.rs app/mac/src/callers.rs
[ "$(gh api repos/2witstudios/PurePoint/releases/tags/v$p --jq '"\(.draft) \(.prerelease)"')" = "false false" ] && echo "ok  PurePoint $p is public" || no "PurePoint $p isn't public"
exit $bad
