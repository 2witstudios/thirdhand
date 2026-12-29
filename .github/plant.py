"""Faults for a trial. plant.py none|page|own|trace"""
import pathlib, sys
def put(path, was, now):
    p = pathlib.Path(path); t = p.read_text(encoding="utf8"); assert t.count(was) == 1, (path, was); p.write_text(t.replace(was, now), encoding="utf8", newline="\n")
C = "crates/windows/src/cursor.rs"; what = sys.argv[1]
if what == "page": put(C, ".filter(|k| system() == Some(k.clone()))", ".filter(|k| page || system() == Some(k.clone()))"); put(C, "let system = ||", "let page = own.as_ref().is_some_and(|n| n.control.in_page());\n        let system = ||")
if what == "own": put(C, "Some(n) => {\n", "Some(n) if !n.control.in_page() => Some(n.key),\n            Some(n) => {\n")
if what == "trace":
    a = "    if let Some(front) = desk::front().filter(|_| s.in_front()) {\n        s.sure(front)?;\n        // An app that draws"
    put("crates/windows/src/keys.rs", a, "    let whose = at.map_or(\"nothing told\", |c| if c.in_page() { \"the page\" } else { \"the app's own\" });\n    clock::trace(&format!(\"a key was judged for {whose}\"));\n" + a)
