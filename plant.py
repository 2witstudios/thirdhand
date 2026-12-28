"""python plant.py FAULT: plants a fault for one row of the unit test."""
import pathlib, sys
HANDS = pathlib.Path("crates/windows/src/choice.rs")
def out(a, b):
    text = HANDS.read_text(encoding="utf-8")
    assert text.count(a) == 1, (text.count(a), a)
    HANDS.write_text(text.replace(a, b), encoding="utf-8", newline="\n")
match sys.argv[1]:
    case "mended": pass
    case "button": out("&& (last.taskbar.is_none() || !now) {", "{")
    case "list": out("(None, (last.windows && now).then_some(true))", "(self.seen, (last.windows && now).then_some(true))")
    case "number": out("(None, (last.windows && now).then_some(true))", "(None, None)")
