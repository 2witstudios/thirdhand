"""Where things are built, and starting and ending apps. Nothing is ended that wasn't started here.
For hosted machines: it opens windows and takes the front."""
import ctypes, http.server, json, os, pathlib, subprocess, sys, threading, time
HERE = pathlib.Path(__file__).resolve().parent; OUT = HERE / "out"; OUT.mkdir(exist_ok=True); APP = "HandFixture"
sh = lambda *a: subprocess.run([str(x) for x in a], capture_output=True, text=True)
CI = "CI" in os.environ; KEPT = OUT / "kept"
def keep(name, **records):
    """On a hosted machine, keep what a failed check leaves: the apps' records and a picture of the screen. Never on a person's."""
    if not CI: return
    at = KEPT / "".join(c if c.isascii() and c.isalnum() else "-" for c in name)[:60]; at.mkdir(parents=True, exist_ok=True)
    for f in OUT.glob("*.json"): (at / f.name).write_bytes(f.read_bytes())
    for k, v in records.items(): (at / f"{k}.json").write_text(json.dumps(v, indent=1), "utf-8")
    picture(at / "screen.png")

BUILT = pathlib.Path(os.environ.get("BUILT", HERE / "build")); BIN = BUILT / "thirdhand.exe"; FULL = BUILT / "at-full.exe"; FIXTURE = BUILT / "HandFixture.exe"
WITNESS = BUILT / "witness.exe"
EDITOR, SHELL, SCRIPTS, SCRIPT = "Notepad", "Command Prompt", "powershell_ise", ("ran.cmd", "@echo ran> \"{mark}\"\n")
ours = {}
def names():
    """Running programs, by name without .exe, with their process ids."""
    rows = [l.split('","') for l in sh("tasklist", "/fo", "csv", "/nh").stdout.splitlines()]; got = {}
    for r in rows:
        if len(r) > 1: got.setdefault(r[0].strip('"').lower().removesuffix(".exe"), set()).add(int(r[1]))
    return got
EXES = {"Calculator": "calculatorapp"}
def pids(name): return names().get(EXES.get(name, name.lower()), set())
def running(name): return bool(pids(name))
TRACE = OUT / "trace.txt"  # what thirdhand's hands say they do, if it was started with THIRDHAND_TRACE
def serve(exe, *args): subprocess.Popen([exe, "serve", *args], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(TRACE, "ab") if "THIRDHAND_TRACE" in os.environ else subprocess.DEVNULL)
DOING = [(time.time(), "nothing yet")]  # the tests' last start of an app, or thirdhand's last call, and when that began or ended
def doing(what): DOING[0] = (time.time(), what)
def app_up(name, *args): doing(f"{name} was started"); ours[name] = subprocess.Popen([BUILT / f"{name}.exe", *args])
def system_up(name, *file):
    # As the person would, without bringing it forward: 4 is "show, don't activate".
    what = {"Calculator": "calc.exe", "Notepad": "notepad.exe"}[name]; si = subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4)
    subprocess.Popen([what, *file], startupinfo=si)
def load(): return 0
def lists_open():
    """How many pop-ups' lists lie on the screen."""
    u = ctypes.windll.user32; u.FindWindowExW.restype = ctypes.c_void_p; h, n = None, 0
    while h := u.FindWindowExW(None, ctypes.c_void_p(h), "ComboLBox", None): n += bool(u.IsWindowVisible(ctypes.c_void_p(h)))
    return n
def picture(to):
    sh("powershell", "-NoProfile", "-Command", "Add-Type -A System.Windows.Forms,System.Drawing; $s=[Windows.Forms.SystemInformation]::VirtualScreen; $b=New-Object Drawing.Bitmap $s.Width,$s.Height; "
       f"[Drawing.Graphics]::FromImage($b).CopyFromScreen($s.Location,[Drawing.Point]::Empty,$s.Size); $b.Save('{to}')")
def close(name):
    """Ask an app the tests opened to close, as its close button does."""
    if name in ours: p = ours.pop(name); p.terminate(); p.wait(); return
    u = ctypes.windll.user32; mine = ours.pop(name + "?", set())
    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    def each(h, _):
        p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p))
        if p.value in mine and u.IsWindowVisible(ctypes.c_void_p(h)): u.PostMessageW(ctypes.c_void_p(top[0] or h), 0x10, None, None)
        return True
    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    def frames(h, _):
        """A Store app's window is inside one drawn by another process."""
        b = ctypes.create_unicode_buffer(64); u.GetClassNameW(ctypes.c_void_p(h), b, 64)
        if b.value == "ApplicationFrameWindow": top[0] = h; u.EnumChildWindows(ctypes.c_void_p(h), each, None); top[0] = None
        return True
    top = [None]
    if mine: u.EnumWindows(each, None); u.EnumWindows(frames, None); time.sleep(.6)
def came_up(moves, since):
    """What was in front from `since` on: when it came, in ms, for how long, and what. The first is whoever had it then."""
    moves = list(moves) + [(time.time(), "")]
    return [(round((t - since) * 1000), round((moves[i + 1][0] - t) * 1000), pathlib.PureWindowsPath(a).name or a) for i, (t, a) in enumerate(moves[:-1]) if moves[i + 1][0] > since]
def astray(name, tries):
    """One line in every run, to count by: how many of the person's keys didn't reach their window. And for each such try, and each in
    which something came up, what came up and when. There should be none."""
    lost = [0 if t["typed"] == t["arrived"] else max(1, len(t["typed"]) - len(t["arrived"])) for t in tries]
    print(f"       KEYS {name}: {sum(n > 0 for n in lost)} of {len(tries)} tries lost any, {sum(lost)} of {sum(len(t['typed']) for t in tries)} keys", flush=True)
    for t, n in zip(tries, lost):
        if n or len(t["came"]) > 1: print(f"       KEYS {name}: {n} lost; in front (from ms, for ms, what): {t['came']}; the agent worked: {t.get('worked')}", flush=True)

class _Last(ctypes.Structure): _fields_ = [("size", ctypes.c_uint), ("at", ctypes.c_uint)]
def idle():
    l = _Last(8, 0); ctypes.windll.user32.GetLastInputInfo(ctypes.byref(l)); return ((ctypes.windll.kernel32.GetTickCount() - l.at) & 0xFFFFFFFF) / 1000
def front_pid():
    u, p = ctypes.windll.user32, ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(u.GetForegroundWindow()), ctypes.byref(p)); return p.value
def program(pid):
    k = ctypes.windll.kernel32; k.OpenProcess.restype = ctypes.c_void_p; h = k.OpenProcess(0x1000, False, pid); b = ctypes.create_unicode_buffer(600); n = ctypes.c_ulong(600)
    if h: k.QueryFullProcessImageNameW(ctypes.c_void_p(h), 0, b, ctypes.byref(n)); k.CloseHandle(ctypes.c_void_p(h))
    return f"{b.value} {pid}"
def front_app(): time.sleep(.005); return program(front_pid())
def watch_front(names):
    """Which of these apps came to the front, over whom, for how long, who came after it, and what was being done then: an app's own start isn't a step of ours."""
    came = []
    def go():
        last, was, left = None, 0, False
        while True:
            pid = front_pid(); now = next((n for n in names if n in ours and ours[n].pid == pid), None)
            if now and now != last: at, what = DOING[0]; came.append(f"{now}, {(time.time() - at) * 1000:.0f} ms after {what}, over {program(was)}")
            if last and now != last: came[-2 if now else -1] += f", for {(time.time() - began) * 1000:.0f} ms"; left = True
            # Between two apps there can be a moment with none in front.
            if left and pid: came[-2 if now else -1] += f", then {program(pid)}"; left = False
            if now != last: began = time.time()
            last, was = now, pid or was; time.sleep(.005)
    threading.Thread(target=go, daemon=True).start(); return came
def opened(name, before):
    """Remember which of an app's processes began since `before`: only those are closed again."""
    ours[name + "?"] = pids(name) - before
def editor_free():
    """Notepad reopens the tabs it had, unsaved ones too, so it is used only when the person said so."""
    tabs = pathlib.Path(os.environ["LOCALAPPDATA"], "Packages/Microsoft.WindowsNotepad_8wekyb3d8bbwe/LocalState/TabState")
    return not running(EDITOR) and (CI or "NOTEPAD_OK" in os.environ or not (tabs.exists() and any(tabs.iterdir())))
def copy_app(to): import shutil; to = to.with_suffix(".exe"); shutil.copy(FIXTURE, to); return to
CHROME_ID = "chrome.exe"
def chrome_up(profile, url, browser="Google/Chrome/Application/chrome.exe"):
    """A Chrome of our own, or an Edge, behind the app in front. 4 is "show, don't activate". A proxy that isn't there keeps it to our own
    pages, which need none. `--host-resolver-rules` brings up a warning that counts as a dialog, and no Escape is sent while there is one."""
    exe = next((p for v in ("ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA") if (p := pathlib.Path(os.environ.get(v, ""), browser)).exists()), None)
    if not exe: raise SystemExit(f"{browser} isn't installed")
    u = ctypes.windll.user32; u.GetForegroundWindow.restype = ctypes.c_void_p; was = u.GetForegroundWindow()
    ours[profile] = subprocess.Popen([exe, f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-sync", "--enable-logging", f"--log-file={OUT / 'chrome.log'}", "--proxy-server=127.0.0.1:9", url], startupinfo=subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4))
    # With a profile of its own, the process started is the browser itself.
    return lambda: ours[profile].pid, lambda: u.SetForegroundWindow(ctypes.c_void_p(was))
def minimise(pid):
    u = ctypes.windll.user32
    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    def each(h, _):
        p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)); b = ctypes.create_unicode_buffer(64); u.GetClassNameW(ctypes.c_void_p(h), b, 64)
        if p.value == pid and b.value == "Chrome_WidgetWin_1" and u.IsWindowVisible(ctypes.c_void_p(h)): u.ShowWindow(ctypes.c_void_p(h), 7)
        return True
    u.EnumWindows(each, None); time.sleep(.5)
def chrome_down(profile): p = ours.pop(profile); p.terminate(); p.wait()
def remove_app(at): at.unlink()

def quiet(seconds=5, patience=90):
    """Wait until nobody has touched the computer for a while. False if they keep using it."""
    end = time.time() + patience
    while idle() < seconds:
        if time.time() > end: return False
        time.sleep(.2)
    return True

class Pages(http.server.ThreadingHTTPServer):
    """A browser that is ended cuts its connection, which is no error. Python breaks off, with every row green, if one is still being printed as it ends."""
    def handle_error(self, *whose):
        print("CUT", round(time.time(), 2), whose[1:], repr(sys.exc_info()[1]), flush=True)
        if not isinstance(sys.exc_info()[1], ConnectionError): super().handle_error(*whose)

class Watch:
    """Which app is in front, sampled all the while: `longest` is each app's longest stay in seconds, by bundle path and process."""
    def __enter__(self): self.longest, self.samples, self.moves, self.on = {}, 0, [], True; self.t = threading.Thread(target=self._run, daemon=True); self.t.start(); return self
    def __exit__(self, *_): self.on = False; self.t.join()
    def _run(self):
        was, since = None, 0
        while self.on:
            now = front_app()
            if now != was: was, since = now, time.time(); self.moves.append((round(since, 3), now))
            self.longest[now] = max(self.longest.get(now, 0), time.time() - since); self.samples += 1
    def stay(self, name): return max([s for a, s in self.longest.items() if name in a], default=None)
