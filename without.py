"""without.py COMMIT: `title` in says.rs as it was right before that commit."""
import pathlib, subprocess, sys
P = "crates/engine/src/says.rs"
def part(t): a = t.index("pub(crate) fn title(app"); b = t.index("\n}\n", a) + 3; return a, b
old = subprocess.run(["git", "show", f"{sys.argv[1]}^:{P}"], capture_output=True, check=True).stdout.decode("utf8"); now = pathlib.Path(P).read_text(encoding="utf8")
a, b = part(old); c, d = part(now); assert old[a:b] != now[c:d]; pathlib.Path(P).write_text(now[:c] + old[a:b] + now[d:], encoding="utf8", newline="\n")
