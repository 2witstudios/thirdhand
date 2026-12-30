"""Has the test print each try with its time, and every answer that tells of a key gone astray: look.py ROOT"""
import sys
root = sys.argv[1] + "/crates/windows/tests/"
def put(p, rs):
    s = open(root + p, encoding="utf8").read()
    for a, b in rs: assert s.count(a) == 1, (p, s.count(a), a); s = s.replace(a, b)
    open(root + p, "w", encoding="utf8").write(s)
put("ours.rs", [("        let out = s.key(\"return\");\n        comes_then", "        let began = Instant::now();\n        let out = s.key(\"return\");\n        let took = began.elapsed().as_micros();\n        comes_then"),
    ("        pause(100);\n        if text(\"Theirs\") != \"their words\" {\n", "        pause(100);\n        eprintln!(\"TRY {n} theirs {} ours {} told {} took {took}\", text(\"Theirs\") != \"their words\", text(\"Contract\") == \"done\", out.contains(astray::TOLD));\n        if text(\"Theirs\") != \"their words\" {\n")])
put("scene/mod.rs", [("        self.engine.act(&self.call, \"Contract\", &steps).text\n", "        let out = self.engine.act(&self.call, \"Contract\", &steps).text;\n        if out.contains(\"just as a key was sent\") {\n            eprintln!(\"ASTRAY for {steps}\");\n        }\n        out\n")])
