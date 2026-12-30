"""Has the person click into their other app just as the key goes, instead of a window of the same one: other.py ROOT, after look.py"""
import sys
p = sys.argv[1] + "/crates/windows/tests/ours.rs"; s = open(p, encoding="utf8").read()
for a, b in [('        s.mine();\n        s.comes("Contract");\n', '        s.they_click("Contract", FIELD);\n        pause(2200);\n        s.mine();\n'),
    ('        let theirs = window("Theirs").unwrap().0 as isize;\n        let comes_then', '        let theirs = s.someone.0 as isize;\n        let comes_then'),
    ('            comes(HWND(theirs as _));\n', '            person::click_in(HWND(theirs as _));\n'),
    ('theirs {} ours {} told {} took {took}", text("Theirs") != "their words",', 'theirs {} ours {} told {} took {took}", !out.contains("FAILED") && text("Contract") != "done",')]:
    assert s.count(a) == 1, (s.count(a), a); s = s.replace(a, b)
open(p, "w", encoding="utf8").write(s)
