"""One set of checks for every test app, through thirdhand. The app's own log decides, not what its window shows.

  check.py APP...      appkit, swiftui, electron, web (Mac); win32, winforms, wpf, winui, electron, web (Windows)

A check that fails is allowed only if quirks.json has it for this app and system. A quirk whose check passes
has had its day: that fails too, so the list stays true.
"""
import http.server, json, os, pathlib, platform, shutil, subprocess, sys, tempfile, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path.insert(0, str(ROOT / "bench"))
from mcp import Client, OUT, picture, start

MAC = sys.platform == "darwin"
SYSTEM = f"macOS {platform.mac_ver()[0].split('.')[0]}" if MAC else "Windows"
QUIRKS = json.loads((HERE / "quirks.json").read_text("utf-8"))
CHROME = "/Applications/Google Chrome.app"
ELECTRON = HERE / "electron/node_modules/electron/dist/Electron.app"


class App:
    """A running test app: how thirdhand finds it, and what it wrote down."""
    def __init__(self, name):
        self.name, self.log = name, OUT / f"proof-{name}.jsonl"; self.log.unlink(missing_ok=True)
        self.profile, self.server = tempfile.mkdtemp(prefix="proof-"), None; self.launched = time.time()
        getattr(self, "open_" + name)()
        self.opened = self.told("ready", seconds=20)
        self.id = self.target()

    def open(self, app, *args): subprocess.run(["open", "-g", "-n", str(app), "--args", *map(str, args)])
    def open_appkit(self): self.open(ROOT / "build/proof/ProofAppKit.app", self.name, self.log)
    def open_swiftui(self): self.open(ROOT / "build/proof/ProofSwiftUI.app", self.name, self.log)
    def open_electron(self): self.open(ELECTRON, HERE / "electron", self.name, self.log)
    def open_web(self):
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
        self.open(CHROME, f"--user-data-dir={self.profile}", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync", f"http://127.0.0.1:{self.server.server_port}/")

    def target(self):
        """The process, since two copies of Chrome or Electron share a name."""
        mark = self.profile if self.name == "web" else str(self.log)
        for l in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines():
            if mark in l and "/MacOS/" in l and "Helper" not in l: return l.split()[0]
        sys.exit(f"{self.name} isn't running")

    def rows(self):
        text = self.log.read_text("utf-8") if self.log.exists() else ""
        return [json.loads(l) for l in text[:text.rfind("\n") + 1].splitlines()]
    def told(self, what, value=..., seconds=2.0):
        """The first such row, waiting for it a while."""
        end = time.time() + seconds
        while True:
            for r in self.rows():
                if r["what"] == what and (value is ... or r["value"] == value): return r
            if time.time() > end: return None
            time.sleep(.02)

    def close(self):
        subprocess.run(["kill", self.id]); time.sleep(.5)
        if self.server: self.server.shutdown()
        shutil.rmtree(self.profile, ignore_errors=True)


def checks(app, c):
    """Yields (name, passed, what was seen)."""
    act = lambda *steps: c.act(app.id, *steps)
    took = app.opened and app.opened["at"] / 1e6 - app.launched
    yield "opens in under 3 seconds", took is not None and took < 3, took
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
    # Its own record of coming forward: from its first moment to its last.
    yield "stays behind throughout", not app.told("front", seconds=0), [r for r in app.rows() if r["what"].startswith("front")]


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
                picture(f"{name}-{check}")
        finally:
            app.close()
            if "PROOF_OUT" in os.environ and app.log.exists(): shutil.copy(app.log, os.environ["PROOF_OUT"])
    print(f"{bad} failed"); return bool(bad)

if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
