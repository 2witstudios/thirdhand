"""gap.py with|without: the moment between the last field and Save lasts 60 ms, so that a click comes in it. Without: a Save that doesn't get the focus isn't refused."""
import subprocess, sys
C = "crates/windows/src/classic.rs"; subprocess.run(["git", "checkout", "--", "crates"], check=True); s = open(C, encoding="utf8", newline="").read()
rs = [("        each &= match focus::window(next, until) {", "        if !all.is_empty() && next.window == node.window { std::thread::sleep(std::time::Duration::from_millis(60)); }\n        each &= match focus::window(next, until) {")]
if sys.argv[1] == "without": rs.append(("            has => has.map_err(|_| No::UNLEFT)?,", "            Err(_) if next.window == node.window => true,\n            has => has.map_err(|_| No::UNLEFT)?,"))
for a, b in rs: assert s.count(a) == 1, a; s = s.replace(a, b)
open(C, "w", encoding="utf8", newline="").write(s)
