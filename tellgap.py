"""Has thirdhand write down when an app held their keyboard, and which key of theirs was told: tellgap.py ROOT"""
import sys
p = sys.argv[1] + "/crates/windows/src/typed.rs"; s = open(p, encoding="utf8").read()
for a, b in [("    let went = went(&mut lock(&TYPED));\n", "    let went = went(&mut lock(&TYPED));\n    let holds: Vec<_> = lock(&TYPED).holds.iter().map(|h| (h.pid, h.from, h.to)).collect();\n    if let Some((pid, at)) = went { clock::trace(&format!(\"TOLD {pid} key at {at}, now {}, holds {holds:?}\", ears::tick())); }\n"),
    ("    tell(|t| t.begins(pid, from));\n", "    clock::trace(&format!(\"HOLD begins {pid} at {from}, now {}\", ears::tick()));\n    tell(|t| t.begins(pid, from));\n"),
    ("    lock(&TYPED).over(ears::tick());\n", "    clock::trace(&format!(\"HOLD over, now {}\", ears::tick()));\n    lock(&TYPED).over(ears::tick());\n")]:
    assert s.count(a) == 1, (s.count(a), a); s = s.replace(a, b)
open(p, "w", encoding="utf8").write(s)
