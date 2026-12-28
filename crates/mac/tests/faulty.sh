#!/bin/bash
# For a trial only: takes one refusal out, and is red if the test `two` doesn't notice.
set -uo pipefail
cd "$(dirname "$0")/.."
test=two
case "$1" in
  bar) test=bar file=src/session/bar.rs from='if kinds::of(&self.key) != Kind::Browser {' to='if window == window || kinds::of(&self.key) != Kind::Browser {' says='^WRONG .*they typed in the address bar alone' ;;
  safari) file=src/session/bar.rs from='if !c.role.writes() ||' to='if c.id == c.id || !c.role.writes() ||' says='^FAILED Safari: [0-9]+ keys astray' ;;
  drawn) file=src/session/ours.rs from='                modal || role == "AXSheet"' to='                window.pid() != 0 || modal || role == "AXSheet"' says='^WRONG .*started by us: Return sent 1 drafts' ;;
esac
[ "$1" = drawn ] && to='                self.pid != 0 || modal || role == "AXSheet"'
cp "$file" "$RUNNER_TEMP/kept.rs"
python3 - "$file" "$from" "$to" <<'P' || exit 1
import sys
file, was, now = sys.argv[1:]
text = open(file).read()
assert text.count(was) == 1, was
open(file, "w").write(text.replace(was, now))
P
program=$(cargo test -p mac-hands --locked --test $test --no-run --message-format json | python3 -c "import json, sys; print([m['executable'] for m in map(json.loads, sys.stdin) if m.get('executable')][-1])")
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$program', 1, 2, 4, 1, 0, 'UNUSED', 0);"
sudo pkill -x tccd
tests/hosted.sh $test
cp "$RUNNER_TEMP/kept.rs" "$file"
grep -E "$says" "$RUNNER_TEMP/said/$test" && echo "FAULT $1: noticed" && exit 0
echo "FAULT $1: NOT noticed"
exit 1
