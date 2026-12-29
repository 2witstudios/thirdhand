"""The mend taken out again."""
import pathlib
p = pathlib.Path("crates/windows/src/cursor.rs"); t = p.read_text(encoding="utf8"); was = ".filter(|k| system() == Some(k.clone()))"; assert t.count(was) == 1
p.write_text(t.replace(was, ""), encoding="utf8", newline="\n")
