"""Writes the time from the last look to the key, and when their window came, into the crate and its test: gap.py ROOT"""
import sys
root = sys.argv[1] + "/crates/windows/"
def put(p, rs):
    s = open(root + p, encoding="utf8").read()
    for a, b in rs: assert s.count(a) == 1, (p, s.count(a), a); s = s.replace(a, b)
    open(root + p, "w", encoding="utf8").write(s)
NOW = "std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() / 100"
put("src/keys.rs", [("    if !there() {\n        return Err(No::Changed);\n    }\n    // SAFETY: the list", f"    let looked = {NOW};\n    if !there() {{\n        eprintln!(\"GAP held back\");\n        return Err(No::Changed);\n    }}\n    // SAFETY: the list"),
    ("    let astray = sent > 0 && !there();\n", f"    let gone = {NOW};\n    let astray = sent > 0 && !there();\n    eprintln!(\"GAP {{looked}} {{gone}} {{astray}}\");\n")])
put("tests/ours.rs", [("            comes(HWND(theirs as _));\n", f"            let a = {NOW};\n            comes(HWND(theirs as _));\n            eprintln!(\"CAME {{a}} {{}}\", {NOW});\n"),
    ("        pause(100);\n        if text(\"Theirs\") != \"their words\" {\n", "        pause(100);\n        eprintln!(\"TRY {n} theirs {} ours {} told {}\", text(\"Theirs\") != \"their words\", text(\"Contract\") == \"done\", out.contains(astray::TOLD));\n        if text(\"Theirs\") != \"their words\" {\n")])
put("src/ears.rs", [("            if key.ExtraInformation as usize != OURS {\n", f"            if key.ExtraInformation as usize == OURS {{\n                eprintln!(\"HEARD {{}}\", {NOW});\n            }}\n            if key.ExtraInformation as usize != OURS {{\n")])
