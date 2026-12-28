import pathlib, sys
SRC = pathlib.Path("crates/windows/src")
def out(name, a):
    text = (SRC / name).read_text(encoding="utf-8"); assert text.count(a) == 1, a
    (SRC / name).write_text(text.replace(a, ""), encoding="utf-8", newline="\n")
match sys.argv[1]:
    case "mended" | "forty" | "numbers": pass
    case "never":
        name = SRC / "choice.rs"; text = name.read_text(encoding="utf-8"); a = "    // Heard already, and the app only came later.\n    if clicked_last(pid) && just_now() {"; assert text.count(a) == 1
        name.write_text(text.replace(a, "    if pid != 0 || clicked_last(pid) && just_now() {"), encoding="utf-8", newline="\n")
    case "heard": out("choice.rs", "    if clicked_last(pid) && just_now() {\n        return false;\n    }\n")
    case "always":
        name = SRC / "ears.rs"; text = name.read_text(encoding="utf-8"); a = "    last >= ears().heard"; assert text.count(a) == 1
        name.write_text(text.replace(a, "    last > 0 || last >= ears().heard"), encoding="utf-8", newline="\n")
