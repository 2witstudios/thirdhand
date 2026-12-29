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
the_sheet_around_something_is_found_through_what_is_between~asking.rs~"" => break,~"" => at = up(&at)?,
a_page_in_a_sheet_is_not_taken_for_the_one_of_the_window~drawn.rs~in_no_sheet(window).chain(window).find(~window.iter().find(
LIST
exit $failed
