"""What is on the clipboard and an agent pastes into a page. A file goes to whoever runs the website, so the person is asked each time; a text isn't one.
What the page got is what counts.   paste.py chrome|edge"""
import shutil, subprocess, sys, time
from web import Web, here
import mcp
from files import folder
if not here.CI: raise SystemExit("this changes what is on the clipboard. Run it in CI")
def put(how, what): subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard -{how} '{what}'"], check=True, timeout=30)
bad = []
def check(name, fine, said=""): print("ok  " if fine else "FAIL", name, "" if fine else said, flush=True); fine or bad.append(name)
class During(list):
    """Something happens while the question is open: the clipboard gets something else."""
    def __init__(self, does): self.does = does
    def append(self, one): super().append(one); len(self) == 1 and self.does()
w = Web("paste", **({} if sys.argv[1] == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"})); a, at = str(w.pid), folder().resolve()
def file(name, size): (at / name).write_bytes(b"x" * size); return str(at / name), f"{name} {size}"
def pasted(c, says, asked=None):
    """What came of Ctrl+V in the page's field: whether it was done, what the person was asked, what the agent heard and what the page got."""
    c.says, c.asked = says, [] if asked is None else asked; since = len(w.posts); ok, out, _ = c.act(a, ("click", "Notes"), ("press", "ctrl+v")); end = time.time() + 2
    while time.time() < end and not any(s["what"] == "pasted" for _, s in w.posts[since:]): time.sleep(.05)
    return ok, [q for q, _, _ in c.asked], out.split("Window now")[0], [s for _, s in w.posts[since:] if s["what"] == "pasted"]
try:
    c = mcp.start(full=True); c.look(a); path, told = file("full.txt", 11); put("LiteralPath", path); ok, asked, out, got = pasted(c, "no")
    check("at Full a copied file goes into the page", not asked and [s["files"] for s in got] == [[told]], (ok, asked, out, got))
    c = mcp.start(chat=True); c.caller = {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}],
        "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}, {"id": "unclear", "what": "unclear", "answer": "allow"}]}
    c.says = "yes"; c.look(a); c.act(a, ("click", "Notes"))
    put("Value", "only words"); ok, asked, out, got = pasted(c, "no"); check("a copied text goes in, and nobody is asked", not asked and [(s["files"], s["text"]) for s in got] == [([], "only words")], (ok, asked, out, got))
    path, told = file("proof.txt", 12); put("LiteralPath", path); ok, asked, out, got = pasted(c, "no"); print("the question:", asked, flush=True)
    check("a copied file is asked about, and a no sends nothing", len(asked) == 1 and "a file" in asked[0] and not got, (ok, asked, out, got))
    ok, asked, out, got = pasted(c, "yes"); check("after a yes the page gets that file", len(asked) == 1 and [s["files"] for s in got] == [[told]], (ok, asked, out, got))
    ok, asked, out, got = pasted(c, "no"); check("that yes doesn't last: the next paste is asked about", len(asked) == 1 and not got, (ok, asked, out, got))
    other, _ = file("other.txt", 13); ok, asked, out, got = pasted(c, "yes", During(lambda: put("LiteralPath", other))); print("changed meanwhile, the agent hears:", out[:500], flush=True)
    check("another file copied while the question is open doesn't go in by that yes", asked and not any(s["files"] for s in got) or len(asked) > 1, (ok, asked, out, got))
    put("Value", "words first"); c.asked = []; ok, asked, out, got = pasted(c, "no"); check("a text goes in again after that", not asked and [s["text"] for s in got] == ["words first"], (ok, asked, out, got))
finally: mcp.stop(); w.close(); shutil.rmtree(at, ignore_errors=True)
print("bad:", bad); sys.exit(bool(bad))
