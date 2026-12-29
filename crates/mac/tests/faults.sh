#!/bin/bash
# Takes one line at a time out of what keeps an agent from a file's name, and sees whether the hands' own tests notice. They open no
# window. It changes the source, so it runs only on a hosted Mac.
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "this changes the source: only on a hosted machine" >&2; exit 1; }
trap 'git checkout -q -- src' EXIT
failed=0
# The test that has to notice it, the file, what stands there, and what is put there.
while IFS='~' read -r test file from to; do
  if ! python3 - "src/$file" "$from" "$to" <<'P'
import sys
at, was, new = sys.argv[1:]
text = open(at).read()
if text.count(was) != 1:
    sys.exit(f"{was!r} is there {text.count(was)} times")
open(at, "w").write(text.replace(was, new))
P
  then echo "FAILED: $test has nothing to change" >&2; failed=1; continue; fi
  # One that doesn't build shows nothing, so the test has to say itself that it failed.
  said=$(cargo test -p mac-hands --lib --locked "$test" 2>&1 </dev/null) || true
  if grep -q "$test ... FAILED" <<< "$said"; then echo "ok $test noticed: $to"; else
    echo "FAILED: $test didn't notice: $to" >&2; tail -20 <<< "$said" >&2; failed=1; fi
  git checkout -q -- src
done <<'LIST'
a_window_over_a_sheet_hangs_on_the_window_below_too~panels.rs~if last {~if true {
a_key_goes_only_to_what_is_known_to_be_no_name_of_a_file~panels.rs~if first.id == RENAMES {~if false && first.id == RENAMES {
the_cursor_is_taken_from_no_name_of_a_file~panels.rs~"AXRow" | "AXCell"~"AXCell"
the_cursor_is_taken_from_no_name_of_a_file~panels.rs~ || all[..at].iter().any(listed)~
what_is_not_known_in_a_window_for_files_is_withheld~panels.rs~is_none_or(|id| id == RENAMES)~is_some_and(|id| id == RENAMES)
what_is_not_known_in_a_window_for_files_is_withheld~panels.rs~let [_, _, Some(id)] = about(c)? else { return Err(Lost::Late) };~let id = about(c)?[2].take().unwrap_or_default();
what_breaks_off_while_there_is_time_is_not_taken_for_an_ordinary_window~panels.rs~Err(Lost::Unclear) => Ok([const { None }; 3])~Err(Lost::Unclear) => Ok([const { Some(String::new()) }; 3])
only_what_can_be_a_window_has_to_say_its_name~panels.rs~id.or(none.then(String::new))~id
only_what_can_be_a_window_has_to_say_its_name~panels.rs~id.or(none.then(String::new))~id.or(Some(String::new()))
a_click_takes_no_name_that_is_being_written_and_none_that_could_be_one~panels.rs~Err(no) => return Err(no),~Err(_) => None,
a_click_takes_no_name_that_is_being_written_and_none_that_could_be_one~panels.rs~(text || may_be_a_name(&near.all))~text
the_sheet_around_something_is_found_through_what_is_between~asking.rs~"" => break,~"" => at = up(&at)?,
LIST
exit $failed
