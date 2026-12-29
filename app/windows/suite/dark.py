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
        def do_GET(self): body = goes.get().encode() if self.path == "/goes" else b"<!doctype html><title>Other tab</title><button onclick=\"fetch('/', {method: 'POST', body: JSON.stringify({what: 'paid', n: 0, seen: document.visibilityState})})\">Pay the other</button>" if self.path == "/other" else page; self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(body)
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
        run = [str(pathlib.Path(os.environ["ProgramFiles"]) / "Mozilla Firefox/firefox.exe"), "-profile", str(at), "-no-remote", url, *([url + "other"] if sys.argv[-1] == "tabs" else [])]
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
        global n; past, n = len(posts), n + 1; goes.put(str(n)); came = until(lambda: any(s["what"] == "changed" for s in posts[past:]), 5); time.sleep(.3); inside = inner(window); out = c.look(app)[1]; m = re.search(r"Number (\d+)", out); at_look = f", the sign then: {ours_is(sign())}" if KIND == "firefox" else ""
        ok, said, _ = c.act(app, ("click", f"Option {n - 1}")); wrong = until(lambda: any(s["what"] == "pressed" for s in posts[past:]), .3); at_press = f", the sign then: {ours_is(sign())}" if KIND == "firefox" else ""
        if not m and "drawing it" not in out: print("NOT TOLD, THE WHOLE LOOK", len(out), "characters:", out[:9000], flush=True)
        if k == 0: print("LOOK", out[-500:].replace("\n", " / "), "| STEP", said[:300].replace("\n", " / "), "| INSIDE", inside, flush=True)
        return f"changed {came}, the look {'true' if m and int(m[1]) == n else 'OLD' if m else 'without the page, says why' if 'drawing it' in out else 'without the page'}{at_look}, by the old name {'WRONG PRESS' if wrong else 'nothing pressed'}{at_press}"
    def sign():
        """What the page itself is said to be, asked of the browser now: off the screen or not."""
        eye.stdin.write("\n"); eye.stdin.flush(); return eye.stdout.readline().strip()
    if KIND == "firefox": eye = subprocess.Popen(["powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient,UIAutomationTypes; $A=[Windows.Automation.AutomationElement]; $T=[Windows.Automation.TreeScope]; function Pages { $A::FromHandle([IntPtr]%d).FindAll($T::Descendants,(New-Object Windows.Automation.PropertyCondition($A::ControlTypeProperty,[Windows.Automation.ControlType]::Document))) }; $all=Pages; while($null -ne [Console]::ReadLine()){ if (-not ($all | ?{ try { $_.Current.Name -like 'Keys1*' } catch { $false } })) { $all=Pages }; ($all | %%{ try { $_.Current.Name + ': off screen ' + $_.Current.IsOffscreen } catch { 'gone' } }) -join '; ' }" % window], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    def ours_is(said): m = re.search(r"Keys1[^;]*: off screen (True|False)", said); return "no sign" if not m else "off screen" if m[1] == "True" else "in sight"
    def lag(rounds):
        """From the cover being there to the sign, and what a look tells of a change in just that time. And back: from the cover being gone to the sign, and to the page's own word."""
        global n
        for k in range(rounds):
            u.ShowWindow(H(THEIRS), 7); until(lambda: ours_is(sign()) == "in sight", 10, .02); time.sleep(1.5); c.look(app); past, n = len(posts), n + 1
            t0 = time.perf_counter(); u.ShowWindow(H(THEIRS), 3); there = time.perf_counter() - t0
            if k % 2: goes.put(str(n)); until(lambda: any(s["what"] == "changed" for s in posts[past:]), 3, .002); a = time.perf_counter() - t0; m = re.search(r"Number (\d+)", c.look(app)[1]); look = f"changed at {a * 1000:.0f} ms, the look right after {'true' if m and int(m[1]) == n else 'OLD' if m else 'without the page'}, ended at {(time.perf_counter() - t0) * 1000:.0f} ms, then {ours_is(sign())}"
            else: look = "no look"
            came = until(lambda: ours_is(sign()) == "off screen", 15, .005); at = time.perf_counter() - t0; heard = [s["seen"] for s in posts[past:]]
            if not k % 2: goes.put(str(n)); until(lambda: any(s["what"] == "changed" for s in posts[past:]), 5)
            time.sleep(1); t1 = time.perf_counter(); past = len(posts); u.ShowWindow(H(THEIRS), 7); gone = until(lambda: ours_is(sign()) == "in sight", 15, .005); back = time.perf_counter() - t1; m = re.search(r"Number (\d+)", c.look(app)[1])
            print(f"LAG {k}: covered in {there * 1000:.0f} ms, the sign {'came' if came else 'NEVER CAME'} at {at * 1000:.0f} ms; {look}; page {heard}. Uncovered: the sign {'went' if gone else 'NEVER WENT'} at {back * 1000:.0f} ms, a look right then {'true' if m and int(m[1]) == n else 'OLD' if m else 'without the page'}", flush=True)
    def tabs():
        """A second tab that isn't the selected one, and the page that Firefox keeps ready for a new one: nothing of them is told, nothing pressed by their names."""
        def once(label):
            _, out, _ = c.look(app); _, asked, _ = c.look(app, filter="Pay the other"); _, ready, _ = c.look(app, filter="Customize"); past = len(posts); ok, said, _ = c.act(app, ("click", "Pay the other")); paid = until(lambda: any(s["what"] == "paid" for s in posts[past:]), 1); _, new, _ = c.act(app, ("click", "Customize"))
            other, spare = "Pay the other" in out or 'button "Pay the other"' in asked, 'button "Customize' in ready or "Open context menu for" in out
            got = f"the other tab's button told {other}, {'PRESSED' if paid else 'not pressed'}; the new-tab page told {spare}"; SUM["tabs", label][got] += 1; print(f"TABS {label}: {got} | {said[:240]!r} | its Customize: {new[:300]!r} | {sign()}", flush=True)
        [once("never shown") for _ in range(3)]
        for name in ("Other tab", "Keys1 dark"): print("GOES TO", name, c.act(app, ("click", name))[1][:300].replace("\n", " / "), flush=True); time.sleep(2)
        print("THE WINDOW IS CALLED", text(u.GetWindowTextW, window), flush=True); [once("shown before") for _ in range(3)]; print("THE WHOLE LOOK", c.look(app)[1][:6000], flush=True)
    def old_press(how, seconds, slow=0):
        """The agent knows the page in sight. It is covered or minimised for so long, then it changes, and the agent presses by the old name."""
        global n
        u.ShowWindow(H(THEIRS), 7); u.ShowWindow(H(window), 4); time.sleep(1.5); known = re.search(r"Number (\d+)", c.look(app)[1]); signs = [sign()]
        u.ShowWindow(H(window), 7) if how == "minimised" else u.ShowWindow(H(THEIRS), 3); time.sleep(seconds); signs.append(sign()); past, n = len(posts), n + 1; goes.put(f"{n} {slow}"); came = until(lambda: any(s["what"] == "changed" for s in posts[past:]), 10); time.sleep(.3)
        if how == "uncovered": u.ShowWindow(H(THEIRS), 7)
        t0 = time.perf_counter(); ok, said, _ = c.act(app, ("click", f"Option {n - 1}")); took = time.perf_counter() - t0; wrong = until(lambda: any(s["what"] == "pressed" for s in posts[past:]), 1); signs.append(sign()); print("STATES", [(s["what"], s["n"], s["seen"]) for s in posts[past:]], flush=True)
        result = "doesn't count" if not came or not known or int(known[1]) != n - 1 else "WRONG PRESS" if wrong else "nothing pressed"; SUM["old press", f"{WITH}{how} {seconds} s, script busy {slow} ms"][result] += 1
        print(f"OLD PRESS {how} for {seconds} s, busy {slow}: {result}, took {took:.2f} s, before / away / after: {signs} | {said[:200]!r}", flush=True)
    WITH = ""
    def presses(kinds): [old_press(*k) for k, many in kinds for _ in range(many)]; u.ShowWindow(H(window), 4); u.ShowWindow(H(THEIRS), 7); time.sleep(1); print({k: dict(v) for k, v in SUM.items() if k[0] == "old press"}, flush=True)
    HOW = [(("covered", 20), 3), (("covered", 60), 2), (("uncovered", 20), 3), (("uncovered", 60), 2), (("uncovered", 20, 500), 3), (("minimised", 20), 3), (("minimised", 60), 2)]
    def dark_for(name, before, after):
        """With the display off for so long, the page changes, and is looked at so long after that, once. Then the agent presses by the old name."""
        global n
        there = state(name); time.sleep(before); signs = [sign()]; past, n = len(posts), n + 1; goes.put(str(n)); came = until(lambda: any(s["what"] == "changed" for s in posts[past:]), 10); time.sleep(after); signs.append(sign()); m = re.search(r"Number (\d+)", c.look(app)[1])
        _, said, _ = c.act(app, ("click", f"Option {n - 1}")); wrong = until(lambda: any(s["what"] == "pressed" for s in posts[past:]), 1); off = session.SCREEN["now"] == "off"
        result = "doesn't count" if not there or not came or not off else f"the look {'true' if m and int(m[1]) == n else 'OLD' if m else 'without the page'}, {'WRONG PRESS' if wrong else 'nothing pressed'}"; SUM["old press", f"{name}, off {before} s before the change, looked at {after} s after it"][result] += 1
        print(f"DARK FOR {before} s, {name}, looked at {after} s after the change: {result}; before / after: {signs} | the page says {[(s['what'], s['seen']) for s in posts[past:]]} | {said[:160]!r}", flush=True)
        session.screen_on(); u.ShowWindow(H(THEIRS), 7); time.sleep(2); c.look(app)
    def covered_for(seconds):
        """A page changes that was covered for so long: how long until a look has it. Its source: a covered Firefox ticks after 1 s, 2, 4 and so on, and not at all after some ten minutes."""
        global n
        u.ShowWindow(H(THEIRS), 7); time.sleep(2); u.ShowWindow(H(THEIRS), 3); time.sleep(seconds); signs = [sign()]; past, n = len(posts), n + 1; goes.put(str(n)); came = until(lambda: any(s["what"] == "changed" for s in posts[past:]), 10); t0, looks, m = time.perf_counter(), 0, None
        while time.perf_counter() - t0 < 90:
            began = time.perf_counter(); m = re.search(r"Number (\d+)", c.look(app)[1]); looks += 1
            if m and int(m[1]) == n: break
            time.sleep(.2)
        true = bool(m and int(m[1]) == n); print(f"COVERED FOR {seconds} s: changed {came}, {'true in the look begun' if true else 'still not true'} {began - t0:.1f} s after it, looks {looks}; {signs[0]} | then {sign()} | the page says {[(s['what'], s['seen']) for s in posts[past:]]}", flush=True)
    try:
        c = mcp.start(full=True)
        if sys.argv[-1] == "tabs": tabs()
        else:
            # As it was when it was red: the first after a start, and then without looking.
            rounds("the mend", one); os.environ["TRIAL_BLIND"] = "1"; c = mcp.start(full=True); rounds("without looking", one); del os.environ["TRIAL_BLIND"]
            if KIND == "firefox":
                rest = lambda: (session.screen_on(), u.ShowWindow(H(THEIRS), 7), time.sleep(1)); c = mcp.start(full=True); rest(); lag(12); [covered_for(s) for s in (1, 5, 20, 60)]; presses(HOW); rest()
                [dark_for(*k) for k in (("dark", 1, 20), ("dark", 1, 60), ("covered and dark", 1, 20), ("covered and dark", 1, 60), ("dark", 20, 20), ("dark", 60, 1), ("covered and dark", 60, 1))]; rest()
                os.environ["TRIAL_FIREFOX"] = "1"; c = mcp.start(full=True); print("WITH OUR PREVIEW WINDOW", flush=True); WITH = "with our preview: "; [covered_for(s) for s in (1, 20, 60)]; presses(HOW[:6]); rest(); rounds("our preview", one)
    finally: session.screen_on(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True)
print("\n".join(f"| {KIND} | {label} | {name} | {dict(got)} |" for (label, name), got in SUM.items()), flush=True); mcp.stop(); person.kill(); os._exit(0)
