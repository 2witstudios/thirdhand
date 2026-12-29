"""plant.py NAME: builds at-full once with one mend taken out, and puts the source back."""
import pathlib, shutil, subprocess, sys
D, S = "crates/windows/src/drawn.rs", "crates/windows/src/sight.rs"
FAULTS = {"early": (S, "(s.bare, s.filled) = (Some(now), false);", "(s.bare, s.filled) = (Some(now), true);"),
          "loading": (D, "        self.busy |= self.lacks_page(top);", "        self.busy |= top == -1 && self.lacks_page(top);"),
          "led": ("crates/windows/src/pages.rs", "if drawn::led(all) {\n                return false;", "if drawn::led(all) {"),
          "bare": (S, "        if sure(page, || says_nothing(page)) {", "        if drawn::inside(page).is_some_and(|w| w.kids().iter().all(drawn::empty)) {"),
          "framed": (S, "    heard(|h| h.framed(page));", "    if page == -1 {\n        heard(|h| h.framed(page));\n    }")}
for name in sys.argv[1:]:
    path, was, now = FAULTS[name]; p = pathlib.Path(path); whole = p.read_text(encoding="utf8"); assert whole.count(was) == 1, name
    p.write_text(whole.replace(was, now), encoding="utf8", newline="\n")
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "thirdhand-windows", "--example", "at-full"], check=True)
    shutil.copy("target/release/examples/at-full.exe", f"app/windows/suite/build/at-full-{name}.exe"); p.write_text(whole, encoding="utf8", newline="\n")
