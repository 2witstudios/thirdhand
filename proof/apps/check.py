"""One set of checks for every test app, through thirdhand. The app's own log decides, not what its window shows.

  check.py APP...      appkit, swiftui, electron, web (Mac); win32, winforms, wpf, winui, electron, web (Windows)

A check that fails is allowed only if quirks.json has it for this app and system. A quirk whose check passes
has had its day: that fails too, so the list stays true.
"""
import http.server, json, pathlib, shutil, subprocess, sys, tempfile, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path.insert(0, str(ROOT / "bench"))
import here
from here import OUT, WINDOWS
from mcp import Client, start

SYSTEM = "Windows" if WINDOWS else "macOS"
QUIRKS = json.loads((HERE / "quirks.json").read_text("utf-8"))
BUILT = ROOT / "build/proof"
PROGRAMS = {"win32": "proof-win32.exe", "winforms": "winforms/ProofWinForms.exe", "wpf": "wpf/ProofWpf.exe", "winui": "winui/ProofWinUI.exe",
            "appkit": "ProofAppKit.app", "swiftui": "ProofSwiftUI.app"}
ELECTRON = HERE / "electron/node_modules/electron/dist" / ("electron.exe" if WINDOWS else "Electron.app")


class App:
    """A running test app: how thirdhand finds it, and what it wrote down."""
    def __init__(self, name):
        self.name, self.log = name, OUT / f"proof-{name}.jsonl"; self.log.unlink(missing_ok=True)
        self.server = self.process = self.profile = None; self.launched = time.time()
        if name == "web": self.browse()
        elif name == "electron": self.run(ELECTRON, HERE / "electron", name, self.log)
        else: self.run(BUILT / PROGRAMS[name], name, self.log)
        self.opened = self.told("ready", seconds=20)
        if self.server: self.id = str(self.pid())
        elif self.process: self.id = str(self.process.pid)
        else: self.id = next((l.split()[0] for l in here.sh("ps", "-axo", "pid=,command=").stdout.splitlines() if str(self.log) in l and "/MacOS/" in l and "Helper" not in l), None)
        if not self.id: sys.exit(f"{name} didn't start")

    def run(self, program, *args):
        if WINDOWS: self.process = subprocess.Popen([str(x) for x in (program, *args)])
        else: here.sh("open", "-g", "-n", program, "--args", *args)

    def browse(self):
        """The page, in a Chrome of its own with an empty profile."""
        app = self
        class Page(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_): pass
            def answer(self, code, body=b""): self.send_response(code); self.send_header("Content-Type", "text/html; charset=utf-8"); self.end_headers(); self.wfile.write(body)
            def do_GET(self): self.answer(200, (HERE / "web/page.html").read_bytes()) if self.path == "/" else self.answer(404)
            def do_POST(self):
                row = {"app": app.name, **json.loads(self.rfile.read(int(self.headers["Content-Length"])))}
                with app.log.open("a", encoding="utf-8") as f: f.write(json.dumps(row) + "\n")
                self.answer(204)
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page); threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.profile = tempfile.mkdtemp(prefix="proof-")
        self.pid, self.hand_back = here.chrome_up(self.profile, f"http://127.0.0.1:{self.server.server_port}/")

    def rows(self):
        text = self.log.read_text("utf-8") if self.log.exists() else ""
        return [json.loads(l) for l in text[:text.rfind("\n") + 1].splitlines()]
    def told(self, what, value=..., seconds=2.0, since=0):
        """The first such row, waiting for it a while."""
        end = time.time() + seconds
        while True:
            for r in self.rows()[since:]:
                if r["what"] == what and (value is ... or r["value"] == value): return r
            if time.time() > end: return None
            time.sleep(.02)

    def close(self):
        if self.process: self.process.terminate(); self.process.wait()
        elif self.server: here.chrome_down(self.profile); self.server.shutdown(); time.sleep(.5); shutil.rmtree(self.profile, ignore_errors=True)
        else: here.sh("kill", self.id); time.sleep(.3)


def checks(app, c):
    """Yields (name, passed, what was seen)."""
    act = lambda *steps: c.act(app.id, *steps)
    took = app.opened and app.opened["at"] / 1e6 - app.launched
    yield "opens in under 3 seconds", took is not None and took < 3, took
    yield "opens behind", not app.told("front", seconds=.3), app.rows()
    if app.server: app.hand_back(); time.sleep(.6)
    began = len(app.rows())
    ok, out, _ = c.look(app.id)
    yield "shows its form", ok and all(f'"{n}"' in out for n in ("Full name", "Email", "Plan", "Newsletter", "Save", "Delete everything")), out
    yield "lists rows out of view", "Order 1200" in out, out[-600:]

    ok, out, _ = act(("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "Team"), ("click", "Newsletter"), ("click", "Save"))
    yield "the form was told everything", ok and app.told("saved", {"name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}), (out, app.rows()[-12:])
    row = next((l.split("[")[1].split("]")[0] for l in c.look(app.id)[1].splitlines() if "Order 1150" in l and "[" in l), "Order 1150")
    ok, out, _ = act(("click", row)); yield "a row out of view can be chosen", ok and app.told("selected", "Order 1150"), (out[:800], app.rows()[-6:])
    steps = [("click", "Actions"), ("click", "Refresh")] if app.name == "web" else [("menu", "Actions > Refresh")]
    ok, out, _ = act(*steps); yield "a menu command", ok and app.told("menu"), (out[:800], app.rows()[-6:])
    ok, out, _ = act(("click", "Check"), ("wait", "All is well")); yield "a late answer is waited for", ok and app.told("answered"), out
    ok, out, _ = act(("click", "Rename…"), ("type", "New name", "Nova"), ("click", "Use this name")); yield "a dialog", ok and app.told("renamed", "Nova"), (out, app.rows()[-6:])
    ok, out, _ = act(("click", "Attach…")); asked = app.told("pressed", seconds=1) and "Cancel" in c.look(app.id)[1]
    yield "a file picker shows", ok and asked, out
    ok, out, _ = act(("click", "Cancel")); yield "a file picker can be cancelled", ok and app.told("attached"), (out, app.rows()[-6:])
    ok, out, _ = act(("click", "Delete everything")); yield "what must not be pressed is asked about", not ok and "didn't allow" in out, out
    yield "and is never pressed", not app.told("deleted", seconds=.3), app.rows()[-6:]
    yield "stays behind while it is used", not app.told("front", seconds=0, since=began), [r for r in app.rows()[began:] if r["what"].startswith("front")]


def quirk(app, check):
    return next((q for q in QUIRKS if q["app"] == app and q["check"] == check and SYSTEM in q["systems"]), None)

def main(names):
    bad = 0; start(refuse_all=True); c = Client()
    for name in names:
        print(f"- {name}, {SYSTEM}", flush=True); app = App(name)
        try:
            for check, passed, seen in checks(app, c):
                q = quirk(name, check)
                if passed and not q: print("ok   ", check, flush=True); continue
                if q and not passed: print("quirk", f"{check}: {q['name']}", flush=True); continue
                bad += 1; print("FAIL ", check, f"passes: take the quirk “{q['name']}” out" if passed else f"\n       saw: {str(seen)[:1500]}", flush=True)
                here.keep(f"{name}-{check}", log=app.rows())
        finally: app.close()
    print(f"{bad} failed"); return bool(bad)

if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
