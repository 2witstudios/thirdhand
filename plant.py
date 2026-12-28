"""python plant.py FAULT: leaves one mend out."""
import pathlib, subprocess, sys
HANDS = pathlib.Path("crates/windows/src/choice.rs")
def out(a, b):
    text = HANDS.read_text(encoding="utf-8")
    assert text.count(a) == 1, (text.count(a), a)
    HANDS.write_text(text.replace(a, b), encoding="utf-8", newline="\n")
match sys.argv[1]:
    case "mended": pass
    case "nowait": out("|| !ears::unheard() {", "|| ears::unheard() || !ears::unheard() {")
    case "ends":
        out(" || !just_now())", ")")
        out("escaped || !now => false", "escaped || (!now && false) => false")
    case "theirs":
        out("""    if chosen {
        // Read""", """    let known = lent.seen.filter(|w| desk::is_list(*w)).is_some() || last.taskbar.is_some() || last.clicked == app;
    if chosen && known {
        // Read""")
    case "number":
        out("if up { last.escaped } else { [VK_LWIN, VK_RWIN, VK_ESCAPE].contains(&key) }", "[VK_LWIN, VK_RWIN, VK_ESCAPE].contains(&key)")
        out("pub(crate) fn pressed(key: VIRTUAL_KEY, up: bool)", "pub(crate) fn pressed(key: VIRTUAL_KEY, _: bool)")
    case "main":
        for part in ["src", "Cargo.toml"]:
            subprocess.run(["git", "checkout", "-q", "59f64cbe", "--", "crates/windows/" + part], check=True)
        HANDS.unlink(missing_ok=True)
