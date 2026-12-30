"""Has thirdhand write down why it told of a key gone astray: say.py ROOT"""
import sys
p = sys.argv[1] + "/crates/windows/src/keys.rs"; s = open(p, encoding="utf8").read()
a = "    if astray {\n        ears::tell(pid, What::KeyAstray, clock::now());\n"
assert s.count(a) == 1
open(p, "w", encoding="utf8").write(s.replace(a, a + '        clock::trace(&format!("ASTRAY key for {front} of {pid} since {since}, now {}: {:?}", ears::tick(), lock(&CAME)));\n'))
