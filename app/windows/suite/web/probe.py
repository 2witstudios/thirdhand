"""Trial, not for main: what a page's window says of itself through UI Automation, right after its browser was opened, while the browser is stopped, and after it; and what a window without an answer of its own says. probe.py chrome|edge"""
from drawing import *
if not here.CI: raise SystemExit("this opens a browser. Run it in CI")
EXE = pathlib.Path(here.__file__).parent / "build/probe.exe"; nt = ctypes.windll.ntdll; nt.NtSuspendProcess.argtypes = nt.NtResumeProcess.argtypes = [H]; ctypes.windll.kernel32.OpenProcess.restype = H
def ask(what, h, times=3):
    for l in subprocess.run([EXE, str(h), str(times)], capture_output=True, text=True, timeout=60).stdout.splitlines(): print(f"PROBE {what}: {l[6:]}", flush=True)
test = Page(sys.argv[1], "undrawn"); person = subprocess.Popen([sys.executable, pathlib.Path(here.__file__).parent / "person.py"], stdout=subprocess.PIPE, text=True); own = json.loads(person.stdout.readline())["value"]
threading.Thread(target=person.stdout.read, daemon=True).start()
try:
    until(lambda: test.since("open", 0), 15); page = next(c for c in each(u.EnumChildWindows, H(test.h)) if cls(c) == "Chrome_RenderWidgetHostHWND" and u.IsWindowVisible(H(c)))
    held = ctypes.windll.kernel32.OpenProcess(0x1FFFFF, False, pid_of(page))
    nt.NtSuspendProcess(held); ask("nobody asked yet, browser stopped", page); nt.NtResumeProcess(held); time.sleep(2)
    ask("asked, browser goes on", page, 6); nt.NtSuspendProcess(held); ask("asked, browser stopped", page); nt.NtResumeProcess(held); time.sleep(2); ask("goes on again", page)
    ask("a window with no answer of its own", own); ask("the browser's window", test.h, 1)
finally: person.kill(); test.w.close()
