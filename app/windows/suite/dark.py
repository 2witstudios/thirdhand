"""What other kinds of app tell, and take, with their window covered and with the display off, nothing locked. Each round something changes by itself.
  dark.py electron <exe> | webview | firefox | win32 | winforms | wpf | winui    [ROUNDS]
For the first three also with thirdhand not looking whether a page is drawn (TRIAL_BLIND), to see whether they tell an old page at all."""
import ctypes.wintypes
import collections, ctypes, http.server, json, os, pathlib, queue, re, subprocess, sys, tempfile, threading, time
import session, here, mcp
KIND, ROUNDS = sys.argv[1], int(sys.argv[-1]) if sys.argv[-1].isdigit() else 10; u, H = ctypes.windll.user32, ctypes.c_void_p; SUM = collections.defaultdict(collections.Counter)
person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); THEIRS = json.loads(person.stdout.readline())["value"]; threading.Thread(target=person.stdout.read, daemon=True).start()
def until(so, seconds, every=.01):
    end = time.time() + seconds
    while not so() and time.time() < end: time.sleep(every)
    return bool(so())
def state(name):
    """In sight and lit, covered and lit, in sight and dark, or covered and dark."""
    u.ShowWindow(H(THEIRS), 3 if name.startswith("covered") else 7); lit = session.SCREEN["now"] != "off"
    if name.endswith("dark") and lit: return session.screen_off()
    if not name.endswith("dark") and not lit: session.screen_on()
    return name.endswith("dark") or session.SCREEN["now"] != "off"
def rounds(label, one):
    for name in ("in sight", "covered", "dark", "covered and dark"):
        for k in range(ROUNDS):
            if not state(name): SUM[label, name]["didn't come about"] += 1; continue
            time.sleep(1.2); got = one(k); held = (session.SCREEN["now"] == "off") == name.endswith("dark"); SUM[label, name][got if held else "doesn't count"] += 1; print(f"ROUND {label}, {name}, {k}: {got}, held {held}", flush=True)
            if name.endswith("dark"): session.screen_on(); time.sleep(.5)
        print("SUM", KIND, label, name, dict(SUM[label, name]), flush=True)
if KIND in ("win32", "winforms", "wpf", "winui"):
    sys.path.append(str(pathlib.Path(os.environ["PROOF"]).resolve() / "proof/apps")); here.WINDOWS, here.close_thirdhand = True, mcp.stop; import check; check.App.how_it_opened = lambda app, shown: ""; c = mcp.start(full=True); app = check.App(KIND)
    def one(k):
        button, word, what = (("Clear after 700 ms", "Cleared", "cleared"), ("Check", "All is well", "answered"))[k % 2]; past = len(app.rows()); ok, out, _ = c.act(app.id, ("click", button)); came = until(lambda: any(r["what"] == what for r in app.rows()[past:]), 4); time.sleep(.1); told = word in c.look(app.id)[1]
        return f"pressed {came}, the look {'true' if told else 'OLD'}, told {'refused' if not ok else 'sent' if 'SENT' in out else 'done'}"
    try: rounds("the mend", one)
    finally: session.screen_on(); app.close()
else:
    page = pathlib.Path("app/windows/suite/web/undrawn.html").read_bytes().replace(b"<title>Undrawn", b"<title>Keys1 dark"); goes, posts = queue.Queue(), []
    class S(http.server.BaseHTTPRequestHandler):
        def do_GET(self): body = goes.get().encode() if self.path == "/goes" else page; self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(body)
        def do_POST(self): posts.append(json.loads(self.rfile.read(int(self.headers["Content-Length"])))); self.send_response(204); self.end_headers()
        def log_message(self, *_): pass
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), S); threading.Thread(target=server.serve_forever, daemon=True).start(); url = f"http://127.0.0.1:{server.server_port}/"; at = pathlib.Path(tempfile.mkdtemp()).resolve()
    made = {**globals()}; exec("import ctypes, http.server, io, os, pathlib, shutil, subprocess, sys, time, urllib.request, zipfile\nfrom ctypes import wintypes as t\n" + pathlib.Path("app/windows/suite/chromium.py").read_text("utf-8").split("bad, page, asked = [], [], []\n")[1].split("def windows():")[0], made)
    if KIND == "electron": (at / "main.js").write_text(made["MAIN"]); (at / "package.json").write_text('{"name":"dark","main":"main.js"}'); run = [str(pathlib.Path(sys.argv[2]).resolve()), str(at), url]
    elif KIND == "webview": run = [str(made["host"](at)), url]
    else:
        # A new profile first shows its terms over the page, and then nothing of the page is told.
        off = {"browser.aboutwelcome.enabled": False, "browser.preonboarding.enabled": False, "termsofuse.bypassNotification": True, "datareporting.policy.dataSubmissionEnabled": False, "datareporting.policy.dataSubmissionPolicyBypassNotification": True, "browser.startup.homepage_override.mstone": "ignore", "browser.shell.checkDefaultBrowser": False, "trailhead.firstrun.didSeeAboutWelcome": True, "browser.spotlight.enabled": False}
        (at / "user.js").write_text("".join(f"user_pref({json.dumps(k)}, {json.dumps(v)});\n" for k, v in off.items()))
        run = [str(pathlib.Path(os.environ["ProgramFiles"]) / "Mozilla Firefox/firefox.exe"), "-profile", str(at), "-no-remote", url]
    ours = subprocess.Popen(run, stderr=subprocess.DEVNULL); EACH = ctypes.WINFUNCTYPE(ctypes.c_int, H, H)
    def text(call, h): b = ctypes.create_unicode_buffer(400); call(H(h), b, 400); return b.value
    def find():
        found = []
        @EACH
        def each(h, _): u.IsWindowVisible(H(h)) and text(u.GetWindowTextW, h).startswith("Keys1") and found.append(h); return True
        u.EnumWindows(each, None); return found
    def inner(h):
        got = []
        @EACH
        def each(x, _): got.append((text(u.GetClassNameW, x), bool(u.IsWindowVisible(H(x))))); return True
        u.EnumChildWindows(H(h), each, None); return got
    until(lambda: find() and posts, 60); window = find()[0]; p = ctypes.wintypes.DWORD(); u.GetWindowThreadProcessId(H(window), ctypes.byref(p)); app = str(p.value); u.SetWindowPos(H(window), None, 60, 60, 900, 560, 0x14); time.sleep(3); n = 0; print("WINDOW", text(u.GetClassNameW, window), "INSIDE", inner(window), flush=True)
    def one(k):
        global n; past, n = len(posts), n + 1; goes.put(str(n)); came = until(lambda: any(s["what"] == "changed" for s in posts[past:]), 5); time.sleep(.3); inside = inner(window); out = c.look(app)[1]; m = re.search(r"Number (\d+)", out)
        ok, said, _ = c.act(app, ("click", f"Option {n - 1}")); wrong = until(lambda: any(s["what"] == "pressed" for s in posts[past:]), .3)
        if k == 0: print("LOOK", out[-500:].replace("\n", " / "), "| STEP", said[:300].replace("\n", " / "), "| INSIDE", inside, flush=True)
        return f"changed {came}, the look {'true' if m and int(m[1]) == n else 'OLD' if m else 'without the page, says why' if 'drawing it' in out else 'without the page'}, by the old name {'WRONG PRESS' if wrong else 'nothing pressed'}"
    def covered_for(seconds):
        """A page changes that was covered for so long: how long until a look has it. Its source: a covered Firefox ticks after 1 s, 2, 4 and so on, and not at all after some ten minutes."""
        global n
        u.ShowWindow(H(THEIRS), 7); time.sleep(2); u.ShowWindow(H(THEIRS), 3); time.sleep(seconds); past, n = len(posts), n + 1; goes.put(str(n)); came = until(lambda: any(s["what"] == "changed" for s in posts[past:]), 10); t0, looks, m = time.perf_counter(), 0, None
        while time.perf_counter() - t0 < 90:
            began = time.perf_counter(); m = re.search(r"Number (\d+)", c.look(app)[1]); looks += 1
            if m and int(m[1]) == n: break
            time.sleep(.2)
        true = bool(m and int(m[1]) == n); print(f"COVERED FOR {seconds} s: changed {came}, {'true in the look begun' if true else 'still not true'} {began - t0:.1f} s after it, looks {looks}", flush=True)
    try:
        c = mcp.start(full=True)
        if KIND == "firefox": [covered_for(s) for s in (1, 5, 20, 60, 1, 20, 60)]; u.ShowWindow(H(THEIRS), 7); time.sleep(1)
        rounds("the mend", one)
        if KIND == "firefox": os.environ["TRIAL_FIREFOX"] = "1"; c = mcp.start(full=True); print("WITH OUR PREVIEW WINDOW", flush=True); [covered_for(s) for s in (1, 20, 60, 60)]; u.ShowWindow(H(THEIRS), 7); time.sleep(1); rounds("our preview", one); del os.environ["TRIAL_FIREFOX"]
        os.environ["TRIAL_BLIND"] = "1"; c = mcp.start(full=True); rounds("without looking", one)
    finally: session.screen_on(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True)
print("\n".join(f"| {KIND} | {label} | {name} | {dict(got)} |" for (label, name), got in SUM.items()), flush=True); mcp.stop(); person.kill(); os._exit(0)
