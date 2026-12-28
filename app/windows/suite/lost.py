"""Where a key goes that a browser loses: the person's app writes down each key it gets."""
import ctypes, functools, http.server, os, pathlib, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks
from ctypes import wintypes as t
from mcp import start
u, k, nt = clicks.u, ctypes.WinDLL("kernel32"), ctypes.WinDLL("ntdll"); k.OpenProcess.restype = t.HANDLE; nt.NtSuspendProcess.argtypes = nt.NtResumeProcess.argtypes = [t.HANDLE]
PAGE = b"<title>Keys1 </title><body><input aria-label=Field value=words style='position:absolute;left:60px;top:40px'><script>addEventListener('keydown',e=>{document.title+=e.key})</script>"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
def title(h): b = ctypes.create_unicode_buffer(400); u.GetWindowTextW(t.HWND(h), b, 400); return b.value
def heard(h): return title(h).split(" ")[1].count("x") if title(h).startswith("Keys1 ") else 0
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def spin(): return [subprocess.Popen([sys.executable, "-c", "while True: pass"]) for _ in range(os.cpu_count())]
for name, exe in (("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe"), ("Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")):
    folder = tempfile.mkdtemp(); b = subprocess.Popen([exe, f"--user-data-dir={folder}", "--no-first-run", "--window-size=640,440", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 20
    while not windows() and time.time() < end: time.sleep(.1)
    window = windows()[0]; time.sleep(1.5); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); pid = p.value; process = k.OpenProcess(0x1F0FFF, False, pid)
    person = clicks.Person(); time.sleep(1)
    def got(since): return [(s["what"], s["value"]) for s in list(person.said) if s["what"] in ("key", "up") and s["at"] >= since]
    c = start(full=True); a = str(pid); c.look(a); c.act(a, ("click", "Field"))
    for mode in ("idle", "busy", "stalling"):
        load = spin() if mode == "busy" else []; on = [mode == "stalling"]
        def stall():
            while on[0]: nt.NtSuspendProcess(process); time.sleep(.04); nt.NtResumeProcess(process); time.sleep(.03)
        eyes = threading.Thread(target=stall); eyes.start()
        # By the engine, as an agent does it.
        sent = theirs = page = 0; words, wrong = {}, []
        for n in range(10):
            person.front(); time.sleep(.6); was, since = heard(window), time.time(); ok, out, ms = c.act(a, ("press", "x")); time.sleep(.3)
            line = (out.splitlines() + ["", ""])[1][:70]; words[line] = words.get(line, 0) + 1; mine = got(since); page += heard(window) - was; sent += "SENT" in out or "1 confirmed" in out; theirs += len(mine)
            if mine: wrong.append((n, mine))
        print(f"RESULT {name}, {mode}, by the engine: {sent} of 10 sent, the page got {page}, the person's app got {theirs} {wrong} {words}", flush=True)
        # And directly, with the person's click right after the key.
        time.sleep(3 if mode != "stalling" else 1); all_ = theirs = page = 0; wrong = []; stopped = mode == "stalling"; on[0] = False; eyes.join()
        for n in range(20):
            u.SetWindowPos(t.HWND(window), None, 0, 0, 0, 0, 0x13); clicks.click(250, 32); time.sleep(.15)
            if u.GetForegroundWindow() != window: continue
            was, since = heard(window), time.time()
            if stopped: nt.NtSuspendProcess(process)
            u.keybd_event(0x58, 0, 0, 0); u.keybd_event(0x58, 0, 2, 0); time.sleep((n % 4) / 1000); clicks.click(985, 685)
            if stopped: time.sleep(.1); nt.NtResumeProcess(process)
            time.sleep(.3); mine = got(since); all_ += 1; page += heard(window) - was; theirs += len(mine)
            if mine: wrong.append((n, mine))
            if u.GetForegroundWindow() != person.window: print("  theirs isn't in front", n, flush=True)
        print(f"RESULT {name}, {mode}, directly: {all_} sent, the page got {page}, the person's app got {theirs} {wrong}", flush=True)
        for l in load: l.kill()
    # Whether it writes keys down at all.
    person.front(); time.sleep(.3); since = time.time(); u.keybd_event(0x58, 0, 0, 0); u.keybd_event(0x58, 0, 2, 0); time.sleep(.3); print("CHECK its own key is written down:", got(since), flush=True)
    person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", str(b.pid)], capture_output=True); subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
