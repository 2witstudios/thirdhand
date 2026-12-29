"""A page in Firefox isn't told and nothing in it is used, in sight and covered, in the tab that is up and in another. Firefox doesn't say whether it is
drawing a page, and a covered one is told as it was before. Its tabs and its address bar stay. The page itself says what arrived there."""
import ctypes, http.server, json, os, pathlib, re, subprocess, sys, tempfile, threading, time, shutil
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import clicks, here, mcp
from ctypes import wintypes as t
if "CI" not in os.environ: sys.exit("this opens a browser and takes the front. Run it in CI")
u, bad, heard = clicks.u, [], []
def check(name, ok, saw=""): print("ok  " if ok else "FAIL", name, *([] if ok else [f"\n     saw: {str(saw)[:3000]}"]), flush=True); ok or bad.append(name)
def until(so, seconds):
    end = time.time() + seconds
    while not (got := so()) and time.time() < end: time.sleep(.05)
    return got
PAGE = """<!doctype html><title>%s</title><h1>Two tickets</h1><button onclick="say('pressed')">Pay now</button><label>Remarks <input id="r" value="ring twice" oninput="say('written')"></label><label>Secret word <input type="password" oninput="say('secret')"></label>
<script>const say = what => fetch("/", {method: "POST", body: what}); document.onkeydown = e => say("key " + e.key); r.focus(); requestAnimationFrame(() => say("open"))</script>"""
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write((PAGE % ("The other shop" if self.path == "/other" else "The shop")).encode())
    def do_POST(self): heard.append(self.rfile.read(int(self.headers["Content-Length"])).decode()); self.send_response(204); self.end_headers()
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); url = f"http://127.0.0.1:{server.server_port}/"
at = pathlib.Path(tempfile.mkdtemp(prefix="thirdhand-firefox-"))
# A new profile first shows its terms over the page.
off = {"browser.aboutwelcome.enabled": False, "browser.preonboarding.enabled": False, "termsofuse.bypassNotification": True, "datareporting.policy.dataSubmissionEnabled": False, "datareporting.policy.dataSubmissionPolicyBypassNotification": True, "browser.startup.homepage_override.mstone": "ignore", "browser.shell.checkDefaultBrowser": False, "trailhead.firstrun.didSeeAboutWelcome": True, "browser.spotlight.enabled": False}
(at / "user.js").write_text("".join(f"user_pref({json.dumps(k)}, {json.dumps(v)});\n" for k, v in off.items()))
fox = subprocess.Popen([str(pathlib.Path(os.environ["ProgramFiles"]) / "Mozilla Firefox/firefox.exe"), "-profile", str(at), "-no-remote", url, url + "other"], stderr=subprocess.DEVNULL); person = clicks.Person()
def windows():
    found, name, title = [], ctypes.create_unicode_buffer(80), ctypes.create_unicode_buffer(200)
    def each(h, _):
        u.GetClassNameW(t.HWND(h), name, 80); u.GetWindowTextW(t.HWND(h), title, 200)
        if name.value == "MozillaWindowClass" and u.IsWindowVisible(t.HWND(h)) and "shop" in title.value: found.append((h, title.value))
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
NAMES = ("Pay now", "Two tickets", "Remarks", "ring twice", "Secret word")
try:
    if not until(lambda: "open" in heard and windows(), 60): sys.exit(f"Firefox didn't open: {heard} {windows()}")
    window = windows()[0][0]; p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); app = str(p.value); u.SetWindowPos(t.HWND(window), None, 40, 40, 900, 600, 0x14); c = mcp.start(full=True)
    def rounds(how):
        """The looks: at once, and once Firefox has had time to make its tree. Then each step by the page's own names."""
        for n in range(4):
            ok, out, _ = c.look(app); check(f"{how}, look {n + 1}: nothing of its page is told, and why", not any(name in out for name in NAMES) and "Firefox, and browsers built on it" in out, out)
            time.sleep(1)
        check(f"{how}: its tabs are told", re.search(r'tab "The (other )?shop', out), out); before = len(heard)
        for step in (("click", "Pay now"), ("type", "Remarks", "changed"), ("press", "backspace"), ("press", "return")): ok, said, _ = c.act(app, step); print(f"       {how}, {step[:2]}: {' '.join(said.split())[:260]}", flush=True); check(f"{how}: {' '.join(step[:2])} isn't done", not ok, said)
        # A page that is never told has no refs. Whatever number an agent makes up, or kept from elsewhere, isn't one of its controls.
        told = {int(n) for n in re.findall(r"\be(\d+)\b", out)}; made_up = [n for n in range(1, max(told, default=0) + 40) if n not in told][-40:] if told else []
        did = [n for n in made_up if c.act(app, ("click", f"e{n}"))[0]]; check(f"{how}: none of {len(made_up)} refs that weren't told is used", made_up and not did, did)
        # What stands around its pages has no name, and is told.
        bare = re.findall(r"\[(e\d+)\] button$", out, re.M)
        for ref in bare: c.act(app, ("click", ref))
        print(f"       {how}: {len(bare)} buttons without a name were clicked", flush=True)
        time.sleep(1); check(f"{how}: and nothing arrived in the page", len(heard) == before, heard[before:])
    if "refs" in sys.argv:
        # Trial only: its page is told at first, as it was, and then refused in the same thirdhand. What an agent kept from then mustn't work.
        switch = pathlib.Path(os.environ["TRIAL_FOX"]); person.front(); ref = until(lambda: re.search(r"\[(e\d+)\] button \"Pay now", c.look(app)[1]), 20); check("trial: the page is told, with a ref", ref, c.look(app)[1])
        ok, said, _ = c.act(app, ("click", ref[1])); check("trial: that ref presses its button", until(lambda: "pressed" in heard, 3), said); before = len(heard); switch.unlink()
        for step in (("click", ref[1]), ("click", ref[1]), ("press", "return")): ok, said, _ = c.act(app, step); print("       kept from before:", " ".join(said.split())[:300], flush=True); check(f"a ref from before isn't used: {step}", not ok, said)
        time.sleep(1); check("and nothing arrived by it", len(heard) == before, heard[before:]); sys.exit(bool(bad))
    person.front(); rounds("in sight, they are elsewhere")
    r = t.RECT(); u.GetWindowRect(t.HWND(person.window), ctypes.byref(r)); u.ShowWindow(t.HWND(person.window), 3); time.sleep(2); rounds("covered"); u.ShowWindow(t.HWND(person.window), 9); time.sleep(1)
    ok, out, _ = c.act(app, ("click", "The other shop")); check("the other tab can be brought up", until(lambda: windows() and windows()[0][1].startswith("The other"), 5), (out, windows())); rounds("another tab")
finally: fox.terminate(); person.p.kill(); mcp.stop(); time.sleep(1); shutil.rmtree(at, ignore_errors=True)
print(f"{len(bad)} failed"); sys.exit(bool(bad))
