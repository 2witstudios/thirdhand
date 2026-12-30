import sys
F, C = "crates/windows/src/focus.rs", "crates/windows/src/classic.rs"; of = "theirs_beside(dialog).is_some_and(|f| !desk::usable(f) && is_over(root(dialog), f))"
p, old, new = {"front-not-asked": (F, of, "owners(root(dialog)).any(|w| !desk::usable(w))"), "any-window": (F, of, "theirs_beside(dialog).is_some_and(|f| !desk::usable(f))"),
    "also-if-on": (F, of, "theirs_beside(dialog).is_some_and(|f| is_over(root(dialog), f))"), "no-word": (C, "if !left {", "if !left && false {")}[sys.argv[1]]
s = open(p, encoding="utf8").read(); assert s.count(old) == 1; open(p, "w", encoding="utf8").write(s.replace(old, new)); print(sys.argv[1], new)
