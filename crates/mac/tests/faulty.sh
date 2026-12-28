#!/bin/bash
# For a trial only: takes one part of the lists' code out, and is red if the test for it doesn't notice.
set -uo pipefail
cd "$(dirname "$0")/.."
# These two are decided apart from any window, so their tests are red every time.
unit() {
  grep -qF "$1" src/popups.rs || { echo "$1 is gone"; exit 1; }
  cp src/popups.rs "$RUNNER_TEMP/kept.rs"
  WAS=$1 NOW=$2 perl -0pi -e 's/\Q$ENV{WAS}\E/$ENV{NOW}/' src/popups.rs
  said=$(cargo test -p mac-hands --lib --locked popups 2>&1); cp "$RUNNER_TEMP/kept.rs" src/popups.rs
  grep -E "panicked at|^  left|^ right|$3" <<< "$said"
  grep -q "^test popups::tests::$3 ... FAILED" <<< "$said" && echo "FAULT $4: noticed" && exit 0
  echo "FAULT $4: NOT noticed"; tail -20 <<< "$said"; exit 1
}
case "$1" in
  named) unit '.saturating_sub(quirks::MENU_NAMED)' '' their_keys_count_from_before_a_list_can_be_seen named ;;
  unseen) unit 'at.is_none() && another' 'at.is_none() && another && false' a_list_they_chose_in_before_it_was_seen_is_told_and_goes_on_being_looked_for unseen ;;
  click) file=src/popups.rs says='FAILED a list that comes after a click elsewhere is shut' meant='a click [0-9]+ ms after: |not within 10 s: their letter in their app' ;;
  slow) file=src/popups/shut.rs says='FAILED a list that is slow to shut' meant='Escape in the form, ours|a key of ours went to the form' ;;
  menu) file=src/popups/shut.rs says="FAILED a list that won't shut is told as open" meant='Escape in the form, ours' ;;
  kept) file=src/windows/open_menus.rs says='FAILED a list whose window is kept out of sight is shut' meant='it counts as open' ;;
  desktop) file=src/windows/open_menus.rs says='FAILED a list on the desktop they left is still open' meant='it counts as shut' ;;
  stands) file=src/popups.rs says="FAILED a list that won't shut is told as open" meant='nobody was told of the key|still stands open|another list was opened' ;;
esac
cp "$file" "$RUNNER_TEMP/kept.rs"
# Also when the step runs out of time: the next fault would meet this one.
trap 'cp "$RUNNER_TEMP/kept.rs" "$file"' EXIT
python3 - "$file" "$1" <<'P' || exit 1
import sys
file, which = sys.argv[1:]
was, now = {
    "click": ("self.at.zip(self.hands.there).is_some_and(|(at, click)| click >= at)", "self.hands.any"),
    "menu": ("Ok(false) if !self.had => Some(seen)", "Ok(false) => Some(seen)"),
    "kept": ("away.unwrap_or(new)", "{ let _ = away; new }"),
    "desktop": ("away.unwrap_or(new)", "{ let _ = away; false }"),
    "stands": ("while !over && (list.at.is_some() || !clock::left(end).is_zero()) {", "while !over && !clock::left(end).is_zero() {"),
}.get(which, (None, None))
changes = [(was, now)]
if which == "slow":
    # An app that is busy, so that it doesn't answer, would get the key as well. That is kept from it in three places:
    # nobody knows of a menu to shut, no time is left once it didn't answer, and it is asked once more right before.
    changes = [("Ok(false) | Err(_) => None,", "Ok(false) => None, Err(_) => self.told.map(|(first, _)| first),"),
               ("|| clock::left(until).is_zero()", ""),
               ("_ => El::app(menus.pid).get(\"AXRole\", soon).is_ok(),", "_ => { let _ = soon; true }")]
text = open(file).read()
for was, now in changes:
    assert text.count(was) == 1, was
    text = text.replace(was, now)
open(file, "w").write(text)
P
program=$(cargo test -p mac-hands --locked --test engine --no-run --message-format json | python3 -c "import json, sys; print([m['executable'] for m in map(json.loads, sys.stdin) if m.get('executable')][-1])")
sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceAccessibility', '$program', 1, 2, 4, 1, 0, 'UNUSED', 0);"
sudo pkill -x tccd
export THIRDHAND_ONLY="${says#FAILED }"
tests/hosted.sh engine
# Red for another reason, such as a form that didn't start, says nothing about the fault. The words stand right after the panic.
if grep -qF "$says" "$RUNNER_TEMP/said/engine" && grep -A3 'panicked at crates/mac/tests/mac/' "$RUNNER_TEMP/said/engine" | grep -E "$meant"; then
  echo "FAULT $1: noticed"
  exit 0
fi
echo "FAULT $1: NOT noticed by what is meant"
grep -A3 'panicked at' "$RUNNER_TEMP/said/engine"
exit 1
