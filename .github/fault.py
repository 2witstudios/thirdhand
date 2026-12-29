"""fault.py NAME: leaves one part out, after taking back the one before."""
import subprocess, sys
C, A = "crates/windows/src/classic.rs", "crates/windows/src/act.rs"
PARTS = {
    "the focus first in Windows Forms": (C, "    if kind != BS_AUTORADIOBUTTON && (own || node.control.role != Role::Radio) {", "    if own && !clicked {"),
    "remembering a field of Windows Forms that had the focus": (A, "if without || !own {", "if without {"),
    "remembering a field written without the focus": (A, "if without || !own {", "if !without && !own {"),
    "entering the fields": (C, "all.iter().map(|u| &u.0).chain([node])", "all.iter().map(|u| &u.0).take(0).chain([node])"),
    "asking whether it was changed": (C, "here(u.1) && text(u.1, until).is_none_or(|t| Some(t) == u.2)", "here(u.1)"),
    "forgetting it once it was left": (C, "!(each && here(u.1))", "!(each && here(u.1) && false)"),
    "refusing if Save itself does not get the focus": (C, "            has => has.map_err(|_| No::UNLEFT)?,", "            Err(_) if next.window == node.window => true,\n            has => has.map_err(|_| No::UNLEFT)?,"),
    "saying that a control did not get the focus": (C, "        if !left {", "        if !left && false {"),
    "asking whether it can still be pressed": (C, "        still_can(node)?;\n        if !left {", "        if !left {"),
}
subprocess.run(["git", "checkout", "--", "crates"], check=True)
path, a, b = PARTS[sys.argv[1]]; s = open(path, encoding="utf8", newline="").read(); assert s.count(a) == 1, a
open(path, "w", encoding="utf8", newline="").write(s.replace(a, b))
