#!/bin/bash
# For a trial only: takes one part of the lists' code out, and is red if the test for it doesn't notice.
set -uo pipefail
cd "$(dirname "$0")/.."
case "$1" in
  click) file=src/popups.rs says='FAILED a list that comes after a click elsewhere is shut' ;;
  slow) file=src/popups/shut.rs says='FAILED a list that is slow to shut' ;;
  menu) file=src/popups/shut.rs says="FAILED a list that won't shut is told as open" ;;
  stands) file=src/popups.rs says="FAILED a list that won't shut is told as open" ;;
  named) file=src/popups.rs says="FAILED what the person chooses in our list isn't ours" ;;
esac
cp "$file" "$RUNNER_TEMP/kept.rs"
python3 - "$file" "$1" <<'P' || exit 1
import sys
file, which = sys.argv[1:]
was, now = {
    "click": ("self.at.zip(self.hands.there).is_some_and(|(at, click)| click >= at)", "self.hands.any"),
    "slow": ("now.since(from) >= quirks::MENU_CLOSES", "now.since(from) >= quirks::MENU_CLOSES / 1000"),
    "menu": ("Ok(false) if !self.had => Some(seen)", "Ok(false) => Some(seen)"),
    "stands": ("while !over && (list.at.is_some() || !clock::left(end).is_zero()) {", "while !over && !clock::left(end).is_zero() {"),
    "named": ("named_late.max(self.asked)", "self.before.max(named_late)"),
}[which]
text = open(file).read()
assert text.count(was) == 1, was
open(file, "w").write(text.replace(was, now))
P
program=$(cargo test -p mac-hands --locked --test engine --no-run --message-format json | python3 -c "import json, sys; print([m['executable'] for m in map(json.loads, sys.stdin) if m.get('executable')][-1])")
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$program', 1, 2, 4, 1, 0, 'UNUSED', 0);"
sudo pkill -x tccd
export THIRDHAND_ONLY="${says#FAILED }"
tests/hosted.sh engine
cp "$RUNNER_TEMP/kept.rs" "$file"
grep -F "$says" "$RUNNER_TEMP/said/engine" && echo "FAULT $1: noticed" && exit 0
echo "FAULT $1: NOT noticed"
exit 1
