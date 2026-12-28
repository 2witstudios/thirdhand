"""What differs between the Mac and Windows for the tests: where things are built, and starting and ending apps.
Nothing is ended that wasn't started here, except on the Mac, where the tests own TextEdit and Calculator."""
import ctypes, faulthandler, http.server, json, os, pathlib, socket, socketserver, subprocess, sys, threading, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; OUT = ROOT / "bench/out"; OUT.mkdir(exist_ok=True); APP = "HandFixture"; WINDOWS = sys.platform == "win32"
sh = lambda *a: subprocess.run([str(x) for x in a], capture_output=True, text=True)
CI = os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"; KEPT = pathlib.Path(os.environ.get("PROOF_OUT", OUT / "kept"))
if not (CI or "--nobody-here" in sys.argv): sys.exit("this opens windows and can take the front. Run it on a hosted machine, through a workflow, or with --nobody-here")
faulthandler.enable()  # a suite ended for taking too long says where it was
def keep(name, **records):
    """On a hosted machine, keep what a failed check leaves: the apps' records and a picture of the screen. Never on a person's."""
    if not CI: return
    at = KEPT / "".join(c if c.isascii() and c.isalnum() else "-" for c in name)[:60]; at.mkdir(parents=True, exist_ok=True)
    for f in OUT.glob("*.json"): (at / f.name).write_bytes(f.read_bytes())
    for k, v in records.items(): (at / f"{k}.json").write_text(json.dumps(v, indent=1), "utf-8")
    picture(at / "screen.png")

if WINDOWS:
    BUILT = ROOT / "build" / os.environ.get("PROFILE", "windows"); BIN = BUILT / "thirdhand.exe"; FIXTURE = BUILT / "HandFixture.exe"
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
    def serve(*args): subprocess.Popen([BIN, "serve", *args], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    def listening(): return any(n.startswith("thirdhand-") for n in os.listdir(r"\\.\pipe"))
    def app_up(name, *args): ours[name] = subprocess.Popen([BUILT / f"{name}.exe", *args])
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
        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def each(h, _):
            p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p))
            if p.value in mine and u.IsWindowVisible(ctypes.c_void_p(h)): u.PostMessageW(ctypes.c_void_p(top[0] or h), 0x10, None, None)
            return True
        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def frames(h, _):
            """A Store app's window is inside one drawn by another process."""
            b = ctypes.create_unicode_buffer(64); u.GetClassNameW(ctypes.c_void_p(h), b, 64)
            if b.value == "ApplicationFrameWindow": top[0] = h; u.EnumChildWindows(ctypes.c_void_p(h), each, None); top[0] = None
            return True
        top = [None]
        if mine: u.EnumWindows(each, None); u.EnumWindows(frames, None); time.sleep(.6)
    class _Last(ctypes.Structure): _fields_ = [("size", ctypes.c_uint), ("at", ctypes.c_uint)]
    def idle():
        l = _Last(8, 0); ctypes.windll.user32.GetLastInputInfo(ctypes.byref(l)); return ((ctypes.windll.kernel32.GetTickCount() - l.at) & 0xFFFFFFFF) / 1000
    def front_app():
        time.sleep(.005); u, k = ctypes.windll.user32, ctypes.windll.kernel32; p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(u.GetForegroundWindow()), ctypes.byref(p))
        k.OpenProcess.restype = ctypes.c_void_p; h = k.OpenProcess(0x1000, False, p); b = ctypes.create_unicode_buffer(600); n = ctypes.c_ulong(600)
        if h: k.QueryFullProcessImageNameW(ctypes.c_void_p(h), 0, b, ctypes.byref(n)); k.CloseHandle(ctypes.c_void_p(h))
        return f"{b.value} {p.value}"
    def watch_front(names):
        """Names of these apps that came to the front, noted as it happens."""
        came = set()
        def go():
            while True:
                p = ctypes.c_ulong(); ctypes.windll.user32.GetWindowThreadProcessId(ctypes.c_void_p(ctypes.windll.user32.GetForegroundWindow()), ctypes.byref(p))
                came.update(n for n in names if n in ours and ours[n].pid == p.value); time.sleep(.005)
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
    def chrome_up(profile, url):
        """A Chrome of our own, behind the app in front. 4 is "show, don't activate"."""
        exe = next((p for v in ("ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA") if (p := pathlib.Path(os.environ.get(v, ""), "Google/Chrome/Application/chrome.exe")).exists()), None)
        if not exe: raise SystemExit("Chrome isn't installed")
        u = ctypes.windll.user32; u.GetForegroundWindow.restype = ctypes.c_void_p; was = u.GetForegroundWindow()
        ours[profile] = subprocess.Popen([exe, f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url], startupinfo=subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4))
        # With a profile of its own, the process started is the browser itself.
        return lambda: ours[profile].pid, lambda: u.SetForegroundWindow(ctypes.c_void_p(was))
    def put_away(*programs):
        """Minimise these programs' windows."""
        u = ctypes.windll.user32; mine = set().union(*map(pids, programs))
        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def each(h, _):
            p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p))
            if u.IsWindowVisible(ctypes.c_void_p(h)) and p.value in mine: u.ShowWindow(ctypes.c_void_p(h), 7)
            return True
        u.EnumWindows(each, None)
    def minimise(pid):
        u = ctypes.windll.user32
        @ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def each(h, _):
            p = ctypes.c_ulong(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)); b = ctypes.create_unicode_buffer(64); u.GetClassNameW(ctypes.c_void_p(h), b, 64)
            if p.value == pid and b.value == "Chrome_WidgetWin_1" and u.IsWindowVisible(ctypes.c_void_p(h)): u.ShowWindow(ctypes.c_void_p(h), 7)
            return True
        u.EnumWindows(each, None); time.sleep(.5)
    def chrome_down(profile): p = ours.pop(profile); p.terminate(); p.wait()
    def remove_app(at): at.unlink()
else:
    BUNDLE = ROOT / "build/thirdhand.app"; BIN = BUNDLE / "Contents/MacOS/thirdhand"; FIXTURE = ROOT / "build/HandFixture.app"
    WITNESS = ROOT / "build/witness"
    EDITOR, SHELL, SCRIPTS, SCRIPT = "TextEdit", "Terminal", "Script Editor", ("ran.command", "#!/bin/sh\ntouch '{mark}'\n")
    def pids(name): return set(sh("pgrep", "-x", name).stdout.split())
    def running(name): return bool(pids(name))
    def serve(*args): sh("open", "-g", "-n", BUNDLE, "--args", "serve", *args)
    def listening():
        with socket.socket(socket.AF_UNIX) as s: return s.connect_ex(str(pathlib.Path.home() / ".thirdhand/thirdhand.sock")) == 0
    def app_up(name, *args): sh("open", "-g", "-n", ROOT / f"build/{name}.app", "--args", *args)
    def system_up(name, *file): sh("open", "-g", "-a", name, *file)
    def load(): return round(os.getloadavg()[0])
    def may_picture():
        """Whether a picture of the screen can be taken without macOS asking the person, which would lie over the next test (run 52207889471). It says whether
        it is allowed, and doesn't ask. But from macOS 15 on it asks also where it is, unless that was approved before: on GitHub's machines that is so for
        their agent alone, if macOS holds that responsible (images/macos/scripts/build/configure-tccdb-macos.sh in actions/runner-images)."""
        allowed = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics").CGPreflightScreenCaptureAccess; allowed.restype = ctypes.c_bool
        path = ctypes.create_string_buffer(4096); _libproc.proc_pidpath(ctypes.CDLL(None).responsibility_get_pid_responsible_for_pid(os.getpid()), path, len(path))
        return CI and allowed() and path.value == b"/opt/hca/hosted-compute-agent"
    def picture(to):
        if may_picture(): sh("screencapture", "-x", to)
        else: print(f"no picture for {pathlib.Path(to).parent.name}: macOS would ask about it")
    def close(name): sh("pkill", "-x", name); time.sleep(.3)
    def opened(name, before): pass
    def editor_free(): return not running(EDITOR)
    def copy_app(to): import shutil; shutil.rmtree(to, ignore_errors=True); shutil.copytree(FIXTURE, to); return to
    def remove_app(at): import shutil; shutil.rmtree(at)
    CHROME_ID = "com.google.Chrome"
    def chrome_up(profile, url):
        """A Chrome of our own, behind the app in front. It takes the front as it starts, whatever `open` was asked, but not if it starts hidden."""
        was = front_app().rsplit(" ", 1)[-1]; pid = lambda: next(int(l.split()[0]) for l in sh("ps", "-axo", "pid=,command=").stdout.splitlines() if profile in l and "/MacOS/Google Chrome " in l)
        sh("open", "-g", "-j", "-n", "-a", "/Applications/Google Chrome.app", "--args", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync", url)
        return pid, lambda: (_app(pid(), "unhide"), bring(was))
    def _app(pid, do): sh("osascript", "-l", "JavaScript", "-e", f"ObjC.import('AppKit'); $.NSRunningApplication.runningApplicationWithProcessIdentifier({pid}).{do}")
    def bring(pid):
        """Gives an app the front as it is. `open` would have Finder make a window, which then lies over the others."""
        if pid.isdigit(): _app(pid, "activateWithOptions(2)")
    def chrome_down(profile): sh("pkill", "-f", profile)
    _cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics").CGEventSourceSecondsSinceLastEventType
    _cg.restype, _cg.argtypes = ctypes.c_double, [ctypes.c_int32, ctypes.c_uint32]
    def idle(): return _cg(0, 0xFFFFFFFF)
    _as = ctypes.CDLL("/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices"); _libproc = ctypes.CDLL("/usr/lib/libproc.dylib")
    def front_app():
        """Asked of macOS directly: starting a program for it is slow, and would miss a short visit. The first time still takes 0.1 to 0.2 s."""
        time.sleep(.002); psn, pid = (ctypes.c_uint32 * 2)(), ctypes.c_int32()
        if _as.GetFrontProcess(psn) or _as.GetProcessPID(psn, ctypes.byref(pid)): return "none"
        path = ctypes.create_string_buffer(4096); _libproc.proc_pidpath(pid, path, len(path))
        return f"{path.value.decode()} {pid.value}"

def close_thirdhand():
    """End a thirdhand that no longer answers, and only the one built here."""
    if WINDOWS: sh("powershell", "-NoProfile", "-Command", f"Get-Process thirdhand -ErrorAction SilentlyContinue | Where-Object Path -eq '{BIN}' | Stop-Process -Force")
    else: sh("pkill", "-9", "-f", BIN)

def quiet(seconds=5, patience=90):
    """Wait until nobody has touched the computer for a while. False if they keep using it."""
    end = time.time() + patience
    while idle() < seconds:
        if time.time() > end: return False
        time.sleep(.2)
    return True

class Pages(http.server.ThreadingHTTPServer):
    """Python's own looks up this computer's name as it starts, and macOS 26 then asks the person about local networks."""
    def server_bind(self): socketserver.TCPServer.server_bind(self); self.server_name, self.server_port = self.server_address[:2]

class Watch:
    """Which app is in front, sampled all the while: `longest` is each app's longest stay in seconds, by bundle path and process. `blind` is the longest it went without looking."""
    def __enter__(self): front_app(); self.longest, self.samples, self.moves, self.on, self.blind, self.looked = {}, 0, [], True, 0, time.time(); self.t = threading.Thread(target=self._run, daemon=True); self.t.start(); return self
    def __exit__(self, *_): self.on = False; self.t.join()
    def _run(self):
        was, since = None, 0
        while self.on:
            now = front_app(); at = time.time(); self.blind, self.looked = max(self.blind, at - self.looked), at
            if now != was: was, since = now, time.time(); self.moves.append((round(since, 3), now))
            self.longest[now] = max(self.longest.get(now, 0), time.time() - since); self.samples += 1
    def stay(self, name): return max([s for a, s in self.longest.items() if name in a], default=None)
