import sys
p = "crates/windows/src/focus.rs"; s = open(p, encoding="utf8").read(); of = "if off && is_over(mine, front) {"
new = {"front-not-asked": "if owners(mine).any(|w| !desk::usable(w)) || off && false {", "any-window": "if off {", "without-the-mend": "if false && off && is_over(mine, front) {", "also-if-on": "if (off || true) && is_over(mine, front) {"}[sys.argv[1]]
assert s.count(of) == 1; open(p, "w", encoding="utf8").write(s.replace(of, new)); print(sys.argv[1], new)
