"""Takes out one of the hands' own checks at a time, and puts the source back.

  plant.py --tests     each fault that a unit test has to notice: exits 1 if one stays green
  plant.py --suites    each fault that a suite on the desktop has to notice, with programs built already: exits 1 if one stays green
  plant.py NAME...     builds a program with that fault for the suites in `web`: build/at-full-NAME.exe, or vouching-NAME.exe"""
import os, pathlib, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
SRC = ROOT / "crates/windows/src"
APP = "../../../app/windows/src/"
# name: file, what is there, what stands there instead
PROGRAMS = {
    "loading": ("drawn.rs", "self.busy |= self.lacks_page(top);", "self.busy |= top == -1 && self.lacks_page(top);"),
    # A control that says it has the cursor is believed: the page's, any, or the browser's own by the look before.
    "page-believed": ("cursor.rs", ".filter(|k| system()", ".filter(|k| n.control.in_page() || system()"),
    "believed": ("cursor.rs", ".filter(|k| system() == Some(k.clone()))", ".filter(|_| system().is_some() || true)"),
    "not-asked": ("cursor.rs", "            Some(n) => {\n", "            Some(n) if !n.control.in_page() => Some(n.key),\n            Some(n) => {\n"),
    # Only what the browser says of an element, and not that the frame begins with it: a website can write all of that itself.
    "leads": ("frames.rs", "around != inside && around != Own::Odd", "around != Own::Odd"),
    # Whom thirdhand believes: who comes by the name from before, and that a connection ends once the yes is taken back.
    "former-believed": (APP + "stays.rs", ".filter(|_| !formerly)", ""),
    "stays-open": (APP + "callers.rs", "ends.iter().filter(its).for_each(|end| end.pipe.close());", "drop((ends.iter().filter(its), Pipe::close as fn(&Pipe)));"),
    "not-held": (APP + "callers.rs", "if !end.client.runs() {", "if !end.client.runs() && end.client.number == 0 {"),
    "not-taken-back": (APP + "callers.rs", "        lock(&self.0.said).0 = Leave::No;\n        host.begin_anew();", "        host.begin_anew();"),
    "led": ("pages.rs", "if drawn::led(all) {\n                return false;", "if drawn::led(all) {"),
    # A key that is still on its way passes for a later one: always, or if it was meant for another field.
    "no-block": ("landed.rs", "let here = same && lock(&KEYS).landed(pid, &self.page, &self.key, self.replaces);", "let here = same;"),
    "field-block": ("landed.rs", "(page(s, at), s.nodes.get(&at.id)?)", "(page(s, at).and(s.nodes.get(&at.id)).map(|n| n.key.clone()), s.nodes.get(&at.id)?)"),
}
# With this fault the suite has to turn red, and to say this.
EXAMPLE = dict.fromkeys(("former-believed", "stays-open", "not-held", "not-taken-back"), "vouching")  # the others are of at-full
SUITES = {
    "page-believed": ("web/elsewhere.py Chrome 6 there", "keys went to the other one"),
    "not-asked": ("web/elsewhere.py Chrome 6 back", "keys went to the other one"),
    "no-block": ("web/landed.py Chrome 6 held typed", "went elsewhere"),
    "field-block": ("web/landed.py Chrome 6 other", "went elsewhere"),
    "believed": ("claims.py wpf", "FAIL no key arrives in a field it wasn't judged for"),
    "former-believed": ("vouch.py who_comes_by_the_former_name", "BELIEVED"),
    "not-held": ("vouch.py a_connection_that_was_left_to_another", "Windows doesn't say just now"),  # it was never looked at, so what it runs is asked too
    "not-taken-back": ("vouch.py taken_back_while_a_question_is_open", "FAIL taken_back_while"),
    "stays-open": ("vouch.py taken_back_while_a_question_is_open", "the connection stays open"),
}
# The same, and before it the test that has to turn red.
TESTS = {
    "another-website": ("frames::tests::a_yes_for_one", "frames.rs", "    is.first() != was.first()\n", "    now.disabled && !now.disabled\n"),
    "nobody-asks": ("frames::tests::a_step_asks", "session.rs", "if frames::another(control, is) {", "if is.label != control.label {"),
    "by-its-kind-alone": ("frames::tests::another_page_begins", "frames.rs", "if around != own =>", "if around != own && document =>"),
    "leads": ("frames::tests::only_the_browser", *PROGRAMS["leads"]),
    # A key that may not have gone is told as one that went, one for the address field isn't counted, and a form that is gone is a password that changed.
    "silent-lost": ("landed::tests::a_key_that_may", "landed.rs", "        Answer::Silent => Answer::Silent,\n", ""),
    "own-uncounted": ("landed::tests::a_key_judged", "landed.rs", "alone && !untold", "(alone || true) && !untold"),
    "read-for-long": ("landed::tests::a_page_that_takes", "landed.rs", "until.min(clock::now() + quirks::READS)", "until"),
    "gone-counts": ("landed::tests::a_password", "landed.rs", "was.is_some() && now.is_some() && was", "was.is_some() && was"),
    "clipped": ("question::plan::tests::no_name_is_wider", "question/plan.rs", "DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0)", "DT_WORDBREAK"),
    "higher-than-the-screen": ("question::plan::tests::a_question_that_the_screen", "question/plan.rs", " && height <= screen.bottom - screen.top", ""),
    "wider-than-the-screen": ("question::plan::tests::a_screen_that_is_too_narrow", "question/plan.rs", "width <= screen.right - screen.left && ", ""),
    "not-measured": ("question::plan::tests::a_question_that_the_screen", "question/plan.rs", " && heading.len() + words.len() < 20_000", ""),
    "another-key-unsaid": ("person::tests::the_key_that_was_taken", "person.rs", "free(*held | MOD_NOREPEAT, *key))", "free(*held | MOD_NOREPEAT, *key)).map(|_| 0)"),
    "any-number": ("frames::tests::a_number_that_says", "frames.rs", "(Some(_), Own::Odd) => Begins::Untold,", "(Some(_), Own::Odd) => Begins::Nothing,"),
    "opened-by-the-key": ("keys::tests::a_window_that_the_key", "keys.rs", "|| open.contains(&now.0))", "|| now.0 != 0)"),
    "only-what-was-there": ("keys::tests::another_app_may", "keys.rs", "(now.1 != to.1 || ", "("),
    "any-path": ("callers::tests::a_program_that_lies", APP + "callers.rs", ".any(|program| programs::same(&runs, program))", ".any(|program| runs.file_name() == program.file_name())"),
    "any-purepoint": ("callers::tests::another_one_than", APP + "callers.rs", "Ok(Some(who)) if who == number => Judged::Yes", "Ok(Some(who)) if who == number || who != 0 => Judged::Yes"),
    "began-later": ("callers::tests::one_that_began_after", APP + "callers.rs", "        if later {", "        if later && number == 0 {"),
    "any-version": ("callers::tests::one_that_is_too_old", APP + "callers.rs", "version(&runs).is_none_or(|version| version < since)", "version(&runs).is_some_and(|version| version < since)"),
    "another-s-version": ("callers::tests::one_that_was_updated", APP + "callers.rs", "if who == number && file() != Some(runs) =>", "if who == number && file().is_none() =>"),
    "no-release": ("programs::tests::a_file_marked", "programs.rs", " && !about.dwFileFlags.contains(VS_FF_PRERELEASE)", ""),
    "busy-is-taken": ("pipe::tests::a_pipe_says_who", "pipe.rs", "Err(why) => why.code() == ERROR_ACCESS_DENIED.to_hresult(),", "Err(_) => true,"),
    "not-held-later": ("callers::tests::a_yes_ends_with", *PROGRAMS["not-held"]),
    "held-open": ("the_one_that_stays_holds", "programs.rs", "CreateProcessW(&exe, line, None, None, false,", "CreateProcessW(&exe, line, None, None, true,"),
    "still-ending": ("once_it_has_quit", APP + "stays.rs", "its.is_none_or(|its| its.ends(ENDS))", "its.is_none_or(|its| its.number != 0)"),
    "name-left-alone": ("the_name_from_before", APP + "stays.rs", "let mut pause = Duration::from_millis(25);", "let mut pause = ENDS;"),
    "without-a-yes": ("callers::tests::without_the_person_s_yes", APP + "callers.rs", "if lock(&self.0.said).0 == Leave::Yes && is_it() && lock(&self.0.said).0 == Leave::Yes {", "if is_it() {"),
    "a-yes-for-any": ("callers::tests::a_yes_is_kept_for", APP + "callers.rs", "programs::same(&now.installed(), &was)", "now.installed() != was || true"),
    "ended-early": ("callers::tests::a_call_that_ended_early", APP + "callers.rs", "Pressed::Nothing if began.elapsed() < PATIENCE =>", "Pressed::Nothing if began.elapsed() < Duration::ZERO =>"),
}


def cargo(*args):
    return subprocess.run(["cargo", *args, "--locked"], cwd=ROOT, capture_output=True, text=True, encoding="utf8", errors="replace")


def planted(file, was, now, then):
    path = SRC / file
    whole = path.read_bytes()
    source = whole.decode("utf8").replace("\r\n", "\n")
    assert source.count(was) == 1, f"{file} has this {source.count(was)} times: {was}"
    try:
        path.write_bytes(source.replace(was, now).encode("utf8"))
        return then()
    finally:
        path.write_bytes(whole)


def notices(name, test, *fault):
    whole = ("--test", "lets_go") if name in ("held-open", "still-ending", "name-left-alone") else ("--bin", "thirdhand") if fault[0].startswith(APP) else None
    out = planted(*fault, lambda: cargo("test", *(("-p", "thirdhand-windows", *whole) if whole else ("-p", "windows-hands", "--lib")), test))
    # A fault that doesn't compile shows nothing: the test itself has to have failed.
    red = bool(re.search(rf"^test {re.escape(test)}\w* \.\.\. FAILED$", out.stdout, re.M))
    print(f"{name}: {'noticed' if red else 'NOT NOTICED'}", flush=True)
    if not red:
        print((out.stdout + out.stderr)[-1500:])
    return red


def turns_red(name, suite, says):
    here = pathlib.Path(__file__).parent
    apart, example = here / f"build-{name}", EXAMPLE.get(name, "at-full")
    shutil.copytree(here / "build", apart, dirs_exist_ok=True)
    shutil.copy(here / f"build/{example}-{name}.exe", apart / f"{example}.exe")
    script, *args = suite.split()
    out = subprocess.run([sys.executable, here / script, *args], cwd=ROOT, env={**os.environ, "BUILT": str(apart)}, capture_output=True, text=True, encoding="utf8", errors="replace")
    red = out.returncode != 0 and says in out.stdout
    print(f"{name}: {'noticed' if red else 'NOT NOTICED'} by {suite}\n{(out.stdout + out.stderr)[-3000:]}", flush=True)
    return red


def builds(name):
    # In a folder of its own: what is built here never lies where a program for people is taken from.
    apart, example = ROOT / "target/planted", EXAMPLE.get(name, "at-full")
    done = planted(*PROGRAMS[name], lambda: cargo("build", "--release", "-p", "thirdhand-windows", "--example", example, "--target-dir", str(apart)))
    if done.returncode:
        sys.exit(done.stderr[-1500:])
    shutil.copy(apart / f"release/examples/{example}.exe", pathlib.Path(__file__).parent / f"build/{example}-{name}.exe")
    print("built with a fault:", name, flush=True)


if sys.argv[1:] == ["--tests"]:
    sys.exit(not all([notices(name, *fault) for name, fault in TESTS.items()]))
if sys.argv[1:] == ["--suites"]:
    sys.exit(not all([turns_red(name, *fault) for name, fault in SUITES.items()]))
for wanted in sys.argv[1:]:
    builds(wanted)
