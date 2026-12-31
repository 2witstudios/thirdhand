"""plant034.py up|itself: puts one fault into the hands, for a trial that has to notice it."""
import sys
p = "crates/windows/src/" + {"up": "ears.rs", "itself": "used.rs"}[sys.argv[1]]; t = open(p, encoding="utf8", newline="").read()
a, b = {"up": ("if buttons & 42 != 0 {", "if buttons & 42 == 99 {"), "itself": ("let itself = desk::titled(window)", "let itself = window != 0 || desk::titled(window)")}[sys.argv[1]]
assert t.count(a) == 1, a
open(p, "w", encoding="utf8", newline="").write(t.replace(a, b))
