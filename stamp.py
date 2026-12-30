"""Writes when the app last answered, when the key was sent and when their window came into the crate and its test: stamp.py ROOT"""
import re, sys
root = sys.argv[1] + "/crates/windows/"; NOW = "(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() / 100) as u64"
def put(p, rs):
    s = open(root + p, encoding="utf8").read()
    for a, b in rs: s, n = re.subn(a, lambda _: b, s); assert n == 1, (p, n, a)
    open(root + p, "w", encoding="utf8").write(s)
put("src/desk.rs", [(r"    ask\(handle, WM_NULL, 0, 0, until\)\.is_some\(\)\n", f"    let there = ask(handle, WM_NULL, 0, 0, until).is_some();\n    PINGED.store({NOW}, std::sync::atomic::Ordering::SeqCst);\n    there\n"), (r"/// Whether the app behind a window still answers\.\n", "pub(crate) static PINGED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);\n/// Whether the app behind a window still answers.\n")])
put("src/keys.rs", [(r"    // SAFETY: the list is passed with the size of what is in it\.\n", f"    let stamp = {NOW};\n    // SAFETY: the list is passed with the size of what is in it.\n"), (r"    // If the front has changed since, whoever came may have got it\.\n", "    eprintln!(\"SENT {} {stamp}\", desk::PINGED.load(std::sync::atomic::Ordering::SeqCst));\n    // If the front has changed since, whoever came may have got it.\n")])
put("tests/ours.rs", [(r"            comes\(HWND\(theirs as _\)\);\n", f"            let a = {NOW};\n            comes(HWND(theirs as _));\n            eprintln!(\"CAME {{a}} {{}}\", {NOW});\n"),
    (r"        pause\(100\);\n        if text\(\"Theirs\"\) != \"their words\" \{\n", "        pause(100);\n        eprintln!(\"TRY {n} theirs {} ours {} told {}\", text(\"Theirs\") != \"their words\", text(\"Contract\") == \"done\", out.contains(astray::TOLD));\n        if text(\"Theirs\") != \"their words\" {\n")])
