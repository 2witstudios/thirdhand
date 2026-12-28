"""python plant.py KIND: base is without the mends. again, seen, now: without that one. mended: with all. All get the trace."""
import pathlib, subprocess, sys
SRC = pathlib.Path("crates/windows/src")
def out(name, a, b=""):
    text = (SRC / name).read_text(encoding="utf-8"); assert text.count(a) == 1, (text.count(a), a)
    (SRC / name).write_text(text.replace(a, b), encoding="utf-8", newline="\n")
def leave_out(kind):
    match kind:
        case "mended": pass
        case "asks" | "once":
            # To ask the taskbar takes 60 ms longer. once: and if something came up meanwhile, nobody asks again.
            out("choice.rs", "last.taskbar.map(uia::id_at))", "last.taskbar.map(|p| { std::thread::sleep(std::time::Duration::from_millis(60)); uia::id_at(p) }))")
            # The front is given back 4 ms later, so that a click as the app comes is heard first, and what it opens isn't there yet.
            out("front.rs", "pub(crate) fn give_back() {\n", "pub(crate) fn give_back() {\n    std::thread::sleep(std::time::Duration::from_millis(4));\n")
            out("choice.rs", "        if desk::front().map(desk::app_of) == there && state(|s| s.turns) == turn {\n", """        let last = *lock(&LAST);
        eprintln!("LOOKED again: seen {:?}, taskbar {:?}, the same {}", lent.seen.map(desk::class), last.taskbar, desk::front().map(desk::app_of) == there);
        if desk::front().map(desk::app_of) == there && state(|s| s.turns) == turn {
""")
            if kind == "once":
                out("choice.rs", "            return ask_for(window);\n        }\n", "            return ask_for(window);\n        }\n        return;\n")
leave_out(sys.argv[1])
if sys.argv[2] == "quiet": sys.exit()
out("front.rs", "    unsafe {\n        let _joined", "    unsafe {\n        clock::trace(&format!(\"ASK {} again, heard {}\", desk::app_of(window), ears::since_called().as_millis()));\n        let _joined")
out("front.rs", "    let noted = state(|s| {\n", """    if state(|s| s.now != pid) {
        clock::trace(&format!("CAME {pid}: called {called:?}, {}", choice::said()));
    }
    let noted = state(|s| {
""")
out("choice.rs", "    if seen.is_some() {\n        state(|s| s.lent.chosen", "    clock::trace(&format!(\"CHOSE {app}: {chosen}, {}\", said()));\n    if seen.is_some() {\n        state(|s| s.lent.chosen")
out("choice.rs", "    let mut last = lock(&LAST);\n    if up {", "    clock::trace(&format!(\"HEARD key {} up {up}\", key.0));\n    let mut last = lock(&LAST);\n    if up {")
out("choice.rs", "    let taskbar = is_taskbar(window).then_some(spot);\n", "    let taskbar = is_taskbar(window).then_some(spot);\n    clock::trace(&format!(\"HEARD a click in {}\", desk::class(window)));\n")
out("choice.rs", "#[cfg(test)]\n", '''pub(crate) fn said() -> String {
    let (l, s) = (*lock(&LAST), state(|s| s.lent));
    let seen = s.seen.map(desk::class);
    format!("last: clicked {} taskbar {:?} escaped {} windows {}; lent {} seen {seen:?} over {} chosen {:?}", l.clicked, l.taskbar, l.escaped, l.windows, s.pid, s.over, s.chosen)
}

#[cfg(test)]
''')

out("front.rs", "    // Another app than before", """    clock::trace(&format!("ASK {}: {:?} is there", desk::app_of(window), desk::front().map(|w| (desk::app_of(w), desk::class(w)))));
    // Another app than before""")
out("front.rs", "        state(|s| s.lent.opened(window, when));\n", """        let since = state(|s| s.lent.opened(window, when));
        clock::trace(&format!("OPENED {} {since:?}", desk::class(window)));
""")
out("choice.rs", "    pub(crate) fn opened(&mut self, window: isize, when: Moment) {\n", """    pub(crate) fn opened(&mut self, window: isize, when: Moment) {
        clock::trace(&format!("opened: {:?} after the lending, {:?} before it", when.since(self.since), self.since.since(when)));
""")
# Written down later, by another thread, so that nothing waits for the console.
out("clock.rs", '        eprintln!("{:.6} {what}", now().0.as_secs_f64());\n', """        static ALL: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        static WRITES: OnceLock<()> = OnceLock::new();
        WRITES.get_or_init(|| {
            drop(std::thread::spawn(|| loop {
                std::thread::park_timeout(Duration::from_millis(100));
                let all = std::mem::take(&mut *ALL.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
                if !all.is_empty() {
                    eprintln!("{}", all.join("\\n"));
                }
            }));
        });
        let line = format!("{:.6} {what}", now().0.as_secs_f64());
        ALL.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line);
""")
