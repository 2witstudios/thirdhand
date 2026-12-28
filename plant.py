"""python plant.py KIND: base is without the mends. again, seen, now: without that one. mended: with all. All get the trace."""
import pathlib, subprocess, sys
SRC = pathlib.Path("crates/windows/src")
def out(name, a, b=""):
    text = (SRC / name).read_text(encoding="utf-8"); assert text.count(a) == 1, (text.count(a), a)
    (SRC / name).write_text(text.replace(a, b), encoding="utf-8", newline="\n")
AGAIN = "    if ears::called() != called {\n"
match sys.argv[1]:
    case "mended": pass
    case "again": out("front.rs", AGAIN, "    if called == 1 {\n")
    case "seen": out("choice.rs", "    if taskbar.is_some() {\n", "    if taskbar.is_some_and(|t| t.0 == -9999) {\n")
    case "now": out("front.rs", "        Some(true) => (clock::now(), Duration::ZERO),", "        Some(true) => (when, Duration::ZERO),")
    case "base": subprocess.run(["git", "checkout", "e493ef88934406d1a77834f6d2e0e23161312d5f", "--", "crates/windows/src"], check=True)
out("front.rs", "    unsafe {\n        let _joined", "    unsafe {\n        clock::trace(&format!(\"ASK {} again, heard {}\", desk::app_of(window), ears::since_called().as_millis()));\n        let _joined")
out("front.rs", "    let noted = state(|s| {\n", """    if state(|s| s.now != pid) {
        clock::trace(&format!("CAME {pid}: called {called:?}, {}", choice::said()));
    }
    let noted = state(|s| {
""")
out("choice.rs", "    let same = of(lent.since,", "    clock::trace(&format!(\"CHOSE {app}: {chosen}, {}\", said()));\n    let same = of(lent.since,")
out("choice.rs", "    let mut last = lock(&LAST);\n    if up {", "    clock::trace(&format!(\"HEARD key {} up {up}\", key.0));\n    let mut last = lock(&LAST);\n    if up {")
out("choice.rs", "    let taskbar = is_taskbar(window).then_some(spot);\n", "    let taskbar = is_taskbar(window).then_some(spot);\n    clock::trace(&format!(\"HEARD a click in {}\", desk::class(window)));\n")
out("choice.rs", "#[cfg(test)]\n", '''pub(crate) fn said() -> String {
    let (l, s) = (*lock(&LAST), state(|s| s.lent));
    let seen = s.seen.map(desk::class);
    format!("last: clicked {} taskbar {:?} escaped {} windows {}; lent {} seen {seen:?} over {} chosen {:?}", l.clicked, l.taskbar, l.escaped, l.windows, s.pid, s.over, s.chosen)
}

#[cfg(test)]
''')
