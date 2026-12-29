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
HOME = pathlib.Path(os.environ["ProgramFiles"]) / "Mozilla Firefox"
def starts(exe, *pages): return subprocess.Popen([str(exe), "-profile", str(at), "-no-remote", *pages], stderr=subprocess.DEVNULL)
fox = starts(HOME / "firefox.exe", url, url + "other"); person = clicks.Person()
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
    # One that has only just begun may not answer for a while, and the look says so. The rows are about what comes after.
    began = time.time(); up = until(lambda: "The app doesn't answer" not in c.look(app)[1], 60); print(f"Firefox answered: {bool(up)}, after {time.time() - began:.1f} s", flush=True)
    def rounds(how):
        """The looks: at once, and once Firefox has had time to make its tree. Then each step by the page's own names."""
        for n in range(4):
            ok, out, _ = c.look(app); check(f"{how}, look {n + 1}: nothing of its page is told, and why", not any(name in out for name in NAMES) and "Firefox, and browsers built on it" in out, out); told = " ".join(out.split()); check(f"{how}, look {n + 1}: and once what to use instead", told.count("Use Chrome or Edge instead") == 1 and "new tab" not in told.split("</window>")[-1], out)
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
    person.front(); rounds("in sight, they are elsewhere")
    r = t.RECT(); u.GetWindowRect(t.HWND(person.window), ctypes.byref(r)); u.ShowWindow(t.HWND(person.window), 3); time.sleep(2); rounds("covered"); u.ShowWindow(t.HWND(person.window), 9); time.sleep(1)
    ok, out, _ = c.act(app, ("click", "The other shop")); check("the other tab can be brought up", until(lambda: windows() and windows()[0][1].startswith("The other"), 5), (out, windows())); rounds("another tab")
    # The same windows in a program that isn't known as a browser, as a mail program can have them: no browser does its work, so it isn't sent to one.
    subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True); fox.terminate(); until(lambda: not windows(), 15); mail = at.with_name(at.name + "-mail"); shutil.copytree(HOME, mail); (mail / "firefox.exe").rename(mail / "mailer.exe"); shutil.rmtree(at / "sessionstore-backups", ignore_errors=True)
    heard.clear(); fox = starts(mail / "mailer.exe", url); check("a mail program: it opened", until(lambda: "open" in heard and windows(), 60), (heard, windows()))
    if windows():
        u.GetWindowThreadProcessId(t.HWND(windows()[0][0]), ctypes.byref(p)); app = str(p.value); until(lambda: "The app doesn't answer" not in c.look(app)[1], 60)
        for n in range(2): out = c.look(app)[1]; time.sleep(1); check(f"a mail program, look {n + 1}: nothing of its page is told, and why, and no browser is named instead", not any(name in out for name in NAMES) and "don't say whether they are drawing it" in out and "Use Chrome or Edge" not in out, out)
        print("       a mail program:", " ".join(out.split("</window>")[-1].split())[:400], flush=True); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True)
finally: fox.terminate(); person.p.kill(); mcp.stop(); time.sleep(1); shutil.rmtree(at, ignore_errors=True); shutil.rmtree(at.with_name(at.name + "-mail"), ignore_errors=True)
print(f"{len(bad)} failed"); sys.exit(bool(bad))
