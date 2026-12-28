"""python plant.py KIND: the second try for the front, with a trace. bare: as it is. mended: it stops if something of theirs
came since the first. still, heard: the mend without that part."""
import pathlib, sys
SRC = pathlib.Path("crates/windows/src")
def out(name, a, b):
    text = (SRC / name).read_text(encoding="utf-8")
    assert text.count(a) == 1, (text.count(a), a)
    (SRC / name).write_text(text.replace(a, b), encoding="utf-8", newline="\n")
kind = sys.argv[1]
out("front.rs", "/// Asks the system to bring a window forward.", '''/// PAUSE=PLACE:MS waits there, so that what they choose comes in between each time.
#[allow(clippy::disallowed_methods)]
fn pause(place: &str) {
    let ms = std::env::var("PAUSE").ok().and_then(|p| p.strip_prefix(place)?.strip_prefix(':')?.parse().ok());
    std::thread::sleep(Duration::from_millis(ms.unwrap_or(0)));
}

fn there() -> String {
    desk::front().map_or("nothing".into(), |w| format!("{} {}", desk::app_of(w), desk::class(w)))
}

/// Asks the system to bring a window forward.''')
out("front.rs", "    held::let_go();\n    // SAFETY", '''    held::let_go();
    let (before, since) = (desk::front(), ears::tick());
    clock::trace(&format!("ASK {}: first, {} is there", desk::app_of(window), there()));
    // SAFETY''')
out("front.rs", "    let Some(front) = desk::front().filter(|f| *f != window) else { return };", '''    pause("early");
    clock::trace(&format!("ASK {}: asked, {} is there", desk::app_of(window), there()));
    let Some(front) = desk::front().filter(|f| *f != window) else { return };''')
text = (SRC / "front.rs").read_text(encoding="utf-8").replace("join_for(window, front)", "join_for(window, front, before, since)")
(SRC / "front.rs").write_text(text, encoding="utf-8", newline="\n")
parts = {"bare": [], "still": ["heard"], "heard": ["still"], "mended": ["still", "heard"]}[kind]
says = {"still": "desk::front() != before", "heard": "ears::switched_since(since)"}
stops = "".join(f'''    if {says[p]} {{
        clock::trace("ASK stops: {p}");
        return;
    }}
''' for p in parts)
out("front.rs", "fn join_for(window: isize, front: isize) {\n", '''fn join_for(window: isize, front: isize, before: Option<isize>, since: u64) {
    pause("late");
    let _ = (before, since);
    clock::trace(&format!("ASK {}: again, {} is there, heard {}", desk::app_of(window), there(), ears::switched_since(since)));
''' + stops)
out("front.rs", "        let _ = SetForegroundWindow(at(window));\n    }\n}\n", '''        let _ = SetForegroundWindow(at(window));
    }
    clock::trace(&format!("ASK {}: asked again, {} is there", desk::app_of(window), there()));
}
''')
out("choice.rs", "    let taskbar = is_taskbar(window).then_some(spot);\n", "    let taskbar = is_taskbar(window).then_some(spot);\n    clock::trace(&format!(\"HEARD a click in {}\", desk::class(window)));\n")
out("choice.rs", "    let mut last = lock(&LAST);\n    if up {", "    clock::trace(&format!(\"HEARD key {} up {up}\", key.0));\n    let mut last = lock(&LAST);\n    if up {")
out("choice.rs", "    let same = of(lent.since,", "    clock::trace(&format!(\"CHOSE {app}: {chosen}, {}\", said()));\n    let same = of(lent.since,")
out("choice.rs", "#[cfg(test)]\n", '''pub(crate) fn said() -> String {
    let (l, s) = (*lock(&LAST), state(|s| s.lent));
    let seen = s.seen.map(desk::class);
    format!("last: clicked {} taskbar {:?} escaped {} windows {}; lent {} seen {seen:?} over {} chosen {:?}", l.clicked, l.taskbar, l.escaped, l.windows, s.pid, s.over, s.chosen)
}

#[cfg(test)]
''')
out("front.rs", "    let noted = state(|s| {\n", '''    if state(|s| s.now != pid) {
        clock::trace(&format!("CAME {pid}: called {called:?}, {}", choice::said()));
    }
    let noted = state(|s| {
''')
