"""A trial: has the hands in this folder write down each question to an app, and the parts they are asked in, with how long each took."""
import re, sys

root = sys.argv[1] + "/crates/mac/src/"

def change(name, does):
    s = open(root + name).read()
    t = does(s)
    assert t != s, name
    open(root + name, "w").write(t)

change("clock.rs", lambda s: s.replace("\n#[cfg(test)]", '''
static PROBED: std::sync::Mutex<Vec<(String, Duration)>> = std::sync::Mutex::new(Vec::new());

/// A question or a part of the work. It is written down as it ends.
#[derive(Debug)]
pub struct Probe(String, Instant);

impl Probe {
    /// Begins one.
    pub fn of(what: impl Into<String>) -> Probe {
        Probe(what.into(), Instant::now())
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let took = self.1.elapsed();
        if let Ok(mut all) = PROBED.lock() {
            all.push((std::mem::take(&mut self.0), took));
        }
    }
}

/// All since the last time.
pub fn probed() -> Vec<(String, Duration)> {
    PROBED.lock().map(|mut all| std::mem::take(&mut *all)).unwrap_or_default()
}

#[cfg(test)]''', 1))

NAMED = {"get": 'format!("get {name}")', "takes": 'format!("takes {name}")', "set": 'format!("set {name}")', "perform": 'format!("perform {action}")', "tell": 'format!("tell {name}")'}

def questions(s):
    out, fn = [], ""
    for line in s.split("\n"):
        m = re.match(r"    (?:pub(?:\(\w+\))? )?fn (\w+)", line)
        fn = m[1] if m else fn
        if "self.hurry(until)" in line and "fn hurry" not in line:
            at = line[:len(line) - len(line.lstrip())]
            what = NAMED.get(fn, 'format!("ask {}", names.1)' if fn == "ask" else f'"{fn}"')
            out.append(f"{at}let _probe = clock::Probe::of({what});")
        out.append(line)
    return "\n".join(out)

change("ax.rs", questions)
for more in ("ax/page.rs", "ax/whole.rs"):
    try:
        change(more, lambda s: questions(s).replace("clock::Probe", "crate::clock::Probe"))
    except FileNotFoundError:
        print("no", more)
change("windows.rs", lambda s: s.replace("    let all = CGWindowListCopyWindowInfo(which, 0)?;", '    let _probe = crate::clock::Probe::of("the window server");\n    let all = CGWindowListCopyWindowInfo(which, 0)?;'))

def parts(names):
    """Each statement that begins with one of these has a part of its own."""
    def does(s):
        lines, out, i = s.split("\n"), [], 0
        while i < len(lines):
            name = next((n for start, n in names if lines[i].strip().startswith(start)), None)
            if name:
                out.append(f'let part = crate::clock::Probe::of("PART {name}");')
                while not lines[i].endswith(";"):
                    out.append(lines[i]); i += 1
                out += [lines[i], "drop(part);"]
            else:
                out.append(lines[i])
            i += 1
        return "\n".join(out)
    return does

change("session.rs", parts([
    ("self.wake.ask(", "wake"), ("let top = self.app.ask(", "which windows"), ("let before = self.drawn.before(", "drawn, before"),
    ("let (mut controls, cut, loading) =", "the controls"), ("let (controls, cut, loading) =", "the controls"), ("let focus = self.focus(focus)", "the cursor"), ("self.listen(until);", "listen"),
    ("let more = panels::withheld(", "withheld"), ("view.file_windows = self.files.windows(", "file windows"),
    ("let waits = self.wake.waits(", "waits"),
]))
change("session.rs", lambda s: re.sub(r"( +)if self\.drawn\.leaves_out\((.*?)\)\? \{", r'''let part = crate::clock::Probe::of("PART drawn, after");
\1let again = self.drawn.leaves_out(\2);
drop(part);
\1if again? {''', s, count=1, flags=re.S))
change("menus.rs", parts([("let mut found = find()?;", "the item"), ("s.files.come(until)?;", "a window that came"), ("s.files.same(until)?;", "the same files"),
    ("panels::may_choose(s, until)?;", "may choose"), ("if s.in_password(until)? {}", "password")]))
change("act.rs", parts([("s.files.still(", "files still"), ("let window = s.drawn.still(", "drawn still"), ("s.listen(until);", "listen")]))
