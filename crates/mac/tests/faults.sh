#!/bin/bash
# Takes one line at a time out of what keeps an agent from a file's name, and sees whether the hands' own tests notice. They open no
# window. It changes the source, so it runs only on a hosted Mac.
#   faults.sh --there    plants none: whether each quotes one place and names a test, which takes a second on any computer
set -euo pipefail
cd "$(dirname "$0")/.."

# The test that has to notice it, the file, what stands there, and what is put there.
faults() {
  cat <<'LIST'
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
windows_are_asked_what_they_are_right_before_the_rows_out_of_view_and_only_then~walk.rs~walk.meet().and_then(|()| walk.fill())?~walk.fill().and_then(|all| walk.meet().map(|()| all))?
windows_are_asked_what_they_are_right_before_the_rows_out_of_view_and_only_then~walk/rows.rs~if !self.out.iter().any(|p| matches!(p, Part::Later(rows, _) if rows.iter().any(unread))) {~if false {
a_window_that_has_no_time_left_is_what_it_said_before_the_rows_unless_it_can_be_one_for_files~panels.rs~earlier.filter(counts).cloned().ok_or(Lost::Late)~Err(Lost::Late)
a_window_that_has_no_time_left_is_what_it_said_before_the_rows_unless_it_can_be_one_for_files~panels.rs~!id.is_empty() || ordinary(role, subrole)~true
a_window_that_has_no_time_left_is_what_it_said_before_the_rows_unless_it_can_be_one_for_files~panels.rs~let [role, subrole, id] = about(c)?.map(Option::unwrap_or_default);~let Ok(told) = about(c) else { continue }; let [role, subrole, id] = told.map(Option::unwrap_or_default);
a_window_that_has_no_time_left_is_what_it_said_before_the_rows_unless_it_can_be_one_for_files~panels.rs~Err(Lost::Late) =>~Err(Lost::Late | Lost::Refused) =>
nothing_more_is_asked_while_the_app_has_the_front_for_us~asking.rs~let Some(met) = &self.met else { return Ok(()) };~let Some(met) = &self.met else { return panels::about(Some(window.clone()), self.until).map(drop) };
the_sheet_around_something_is_found_through_what_is_between~asking.rs~"" => break,~"" => at = up(&at)?,
LIST
}

# One that has nothing to change would be a fault that nobody tries, so none is tried then.
faults | python3 -c '
import pathlib, sys
tests = "".join(f.read_text() for f in pathlib.Path("tests/unit").rglob("*.rs"))
bad = 0
for line in sys.stdin.read().splitlines():
    test, file, was, _ = line.split("~")
    there, named = pathlib.Path("src", file).read_text().count(was), tests.count(f"fn {test}(")
    if (there, named) != (1, 1):
        bad += 1
        print(f"FAILED: {file} says {was!r} {there} times, and {named} tests are called {test}", file=sys.stderr)
sys.exit(bad > 0)'
[ "${1:-}" != --there ] || { echo "$(faults | wc -l) faults, each in one place"; exit; }

[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "this changes the source: only on a hosted machine" >&2; exit 1; }
trap 'git checkout -q -- src' EXIT
failed=0
while IFS='~' read -r test file from to; do
  python3 - "src/$file" "$from" "$to" <<'P'
import sys
at, was, new = sys.argv[1:]
text = open(at).read()
open(at, "w").write(text.replace(was, new))
P
  # One that doesn't build shows nothing, so the test has to say itself that it failed.
  said=$(cargo test -p mac-hands --lib --locked "$test" 2>&1 </dev/null) || true
  if grep -q "$test ... FAILED" <<< "$said"; then echo "ok $test noticed: $to"; else
    echo "FAILED: $test didn't notice: $to" >&2; tail -20 <<< "$said" >&2; failed=1; fi
  git checkout -q -- src
done < <(faults)
exit $failed
