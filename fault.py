"""Plants one fault in a checkout: fault.py ROOT NAME"""
import sys
f = {"no-wait": ("quirks.rs", "TAKEN: Duration = Duration::from_millis(20)", "TAKEN: Duration = Duration::from_millis(0)"), "closed-too": ("keys.rs", "astray = desk::shown(front) && ", "astray = "),
     "gone-again": ("ears.rs", "        keys::came(window.0 as isize, at());\n", "")}[sys.argv[2]]
p = f"{sys.argv[1]}/crates/windows/src/{f[0]}"; s = open(p, encoding="utf8").read(); assert s.count(f[1]) == 1, f; open(p, "w", encoding="utf8").write(s.replace(f[1], f[2]))
