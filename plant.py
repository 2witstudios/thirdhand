"""python plant.py PART: leaves that part of the mend out."""
import pathlib, sys
SRC = pathlib.Path("crates/windows/src")
def out(name, a, b):
    text = (SRC / name).read_text(encoding="utf-8"); assert text.count(a) == 1, (text.count(a), a)
    (SRC / name).write_text(text.replace(a, b), encoding="utf-8", newline="\n")
match sys.argv[1]:
    case "again": out("front.rs", "    if ears::called() != called {\n", "    if called == 1 {\n")
    case "seen": out("choice.rs", "    if taskbar.is_some() {\n", "    if taskbar.is_some_and(|t| t.0 == -9999) {\n")
    case "now": out("front.rs", "        Some(true) => (clock::now(), Duration::ZERO),", "        Some(true) => (when, Duration::ZERO),")
    case "turn": out("choice.rs", "    if goes && desk::front().map(desk::app_of) == there && state(|s| s.turns) == turn {", "    if goes {")
