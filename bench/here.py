"""What differs between the Mac and Windows for the tests: where things are built, and starting and ending apps.
Nothing is ended that wasn't started here, except on the Mac, where the tests own TextEdit and Calculator."""
import ctypes, os, pathlib, subprocess, sys, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; OUT = ROOT / "bench/out"; OUT.mkdir(exist_ok=True); APP = "HandFixture"; WINDOWS = sys.platform == "win32"
sh = lambda *a: subprocess.run([str(x) for x in a], capture_output=True, text=True)

if WINDOWS:
    BUILT = ROOT / "build" / os.environ.get("PROFILE", "windows"); BIN = BUILT / "thirdhand.exe"; FIXTURE = BUILT / "HandFixture.exe"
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
    def app_up(name, *args): ours[name] = subprocess.Popen([BUILT / f"{name}.exe", *args])
    def system_up(name, *file):
        # As the person would, without bringing it forward: 4 is "show, don't activate".
        what = {"Calculator": "calc.exe", "Notepad": "notepad.exe"}[name]; si = subprocess.STARTUPINFO(dwFlags=1, wShowWindow=4)
        subprocess.Popen([what, *file], startupinfo=si)
    def load(): return 0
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
    def watch_front(names):
        """Names of these apps that came to the front, noted as it happens."""
        import threading; came = set()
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
        return not running(EDITOR) and ("NOTEPAD_OK" in os.environ or not (tabs.exists() and any(tabs.iterdir())))
    def copy_app(to): import shutil; to = to.with_suffix(".exe"); shutil.copy(FIXTURE, to); return to
    def remove_app(at): at.unlink()
else:
    BUNDLE = ROOT / "build/thirdhand.app"; BIN = BUNDLE / "Contents/MacOS/thirdhand"; FIXTURE = ROOT / "build/HandFixture.app"
    EDITOR, SHELL, SCRIPTS, SCRIPT = "TextEdit", "Terminal", "Script Editor", ("ran.command", "#!/bin/sh\ntouch '{mark}'\n")
    def pids(name): return set(sh("pgrep", "-x", name).stdout.split())
    def running(name): return bool(pids(name))
    def serve(*args): sh("open", "-g", "-n", BUNDLE, "--args", "serve", *args)
    def app_up(name, *args): sh("open", "-g", "-n", ROOT / f"build/{name}.app", "--args", *args)
    def system_up(name, *file): sh("open", "-g", "-a", name, *file)
    def load(): return round(os.getloadavg()[0])
    def close(name): sh("pkill", "-x", name); time.sleep(.3)
    def opened(name, before): pass
    def editor_free(): return not running(EDITOR)
    def copy_app(to): import shutil; shutil.rmtree(to, ignore_errors=True); shutil.copytree(FIXTURE, to); return to
    def remove_app(at): import shutil; shutil.rmtree(at)
