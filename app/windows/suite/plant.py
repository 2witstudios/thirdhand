"""Takes out one of the hands' own checks at a time, and puts the source back.

  plant.py --tests     each fault that a unit test has to notice: exits 1 if one stays green
  plant.py NAME...     builds a program with that fault for the suites in `web`: build/at-full-NAME.exe"""
import pathlib, re, shutil, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
SRC = ROOT / "crates/windows/src"
# name: file, what is there, what stands there instead
PROGRAMS = {
    "loading": ("drawn.rs", "self.busy |= self.lacks_page(top);", "self.busy |= top == -1 && self.lacks_page(top);"),
    # Only what the browser says of an element, and not that the frame begins with it: a website can write all of that itself.
    "leads": ("frames.rs", "around != inside && around != Own::Odd", "around != Own::Odd"),
    "led": ("pages.rs", "if drawn::led(all) {\n                return false;", "if drawn::led(all) {"),
}
# The same, and before it the test that has to turn red.
TESTS = {
    "another-website": ("frames::tests::a_yes_for_one", "frames.rs", "    is.first() != was.first()\n", "    now.disabled && !now.disabled\n"),
    "nobody-asks": ("frames::tests::a_step_asks", "session.rs", "if frames::another(control, is) {", "if is.label != control.label {"),
    "by-its-kind-alone": ("frames::tests::another_page_begins", "frames.rs", "if around != own =>", "if around != own && document =>"),
    "leads": ("frames::tests::only_the_browser", *PROGRAMS["leads"]),
    "clipped": ("question::plan::tests::no_name_is_wider", "question/plan.rs", "DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0)", "DT_WORDBREAK"),
    "higher-than-the-screen": ("question::plan::tests::a_question_that_the_screen", "question/plan.rs", " && height <= screen.bottom - screen.top", ""),
    "wider-than-the-screen": ("question::plan::tests::a_screen_that_is_too_narrow", "question/plan.rs", "width <= screen.right - screen.left && ", ""),
    "not-measured": ("question::plan::tests::a_question_that_the_screen", "question/plan.rs", " && heading.len() + words.len() < 20_000", ""),
    "any-number": ("frames::tests::a_number_that_says", "frames.rs", "(Some(_), Own::Odd) => Begins::Untold,", "(Some(_), Own::Odd) => Begins::Nothing,"),
    "opened-by-the-key": ("keys::tests::a_window_that_the_key", "keys.rs", "|| open.contains(&now.0))", "|| now.0 != 0)"),
    "only-what-was-there": ("keys::tests::another_app_may", "keys.rs", "(now.1 != to.1 || ", "("),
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
    out = planted(*fault, lambda: cargo("test", "-p", "windows-hands", "--lib", test))
    # A fault that doesn't compile shows nothing: the test itself has to have failed.
    red = bool(re.search(rf"^test {re.escape(test)}\w* \.\.\. FAILED$", out.stdout, re.M))
    print(f"{name}: {'noticed' if red else 'NOT NOTICED'}", flush=True)
    if not red:
        print((out.stdout + out.stderr)[-1500:])
    return red


def builds(name):
    # In a folder of its own: what is built here never lies where a program for people is taken from.
    apart = ROOT / "target/planted"
    done = planted(*PROGRAMS[name], lambda: cargo("build", "--release", "-p", "thirdhand-windows", "--example", "at-full", "--target-dir", str(apart)))
    if done.returncode:
        sys.exit(done.stderr[-1500:])
    shutil.copy(apart / "release/examples/at-full.exe", pathlib.Path(__file__).parent / f"build/at-full-{name}.exe")
    print("built with a fault:", name, flush=True)


if sys.argv[1:] == ["--tests"]:
    sys.exit(not all([notices(name, *fault) for name, fault in TESTS.items()]))
for wanted in sys.argv[1:]:
    builds(wanted)
