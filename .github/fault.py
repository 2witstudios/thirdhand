"""fault.py NAME: leaves one part out, after taking back the one before."""
import subprocess, sys
C, A = "crates/windows/src/classic.rs", "crates/windows/src/act.rs"
PARTS = {
    "the focus first in Windows Forms": (C, "    if kind != BS_AUTORADIOBUTTON && node.control.role != Role::Radio {", "    if own && !clicked {"),
    "remembering a field of Windows Forms that had the focus": (A, "if without || !own {", "if without {"),
    "remembering a field written without the focus": (A, "if without || !own {", "if !without && !own {"),
    "entering the fields": (C, "    for (field, ..) in &all {", "    for (field, ..) in all.iter().take(0) {"),
    "asking whether it was changed": (C, "here(u.1) && text(u.1, until).is_none_or(|t| Some(t) == u.2)", "here(u.1)"),
    "forgetting it once it was left": (C, "!(there && here(u.1))", "!(there && here(u.1) && false)"),
}
subprocess.run(["git", "checkout", "--", "crates"], check=True)
path, a, b = PARTS[sys.argv[1]]; s = open(path, encoding="utf8", newline="").read(); assert s.count(a) == 1, a
open(path, "w", encoding="utf8", newline="").write(s.replace(a, b))
