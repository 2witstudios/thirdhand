"""Where a key goes that a browser loses: the person's app writes down each key it gets, down and up."""
import ctypes, http.server, os, pathlib, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks
from ctypes import wintypes as t
from mcp import start
u, k, nt = clicks.u, ctypes.WinDLL("kernel32"), ctypes.WinDLL("ntdll"); k.OpenProcess.restype = t.HANDLE; nt.NtSuspendProcess.argtypes = nt.NtResumeProcess.argtypes = [t.HANDLE]
PAGE = b"<title>Keys1</title><body><input aria-label=Field value=words style='position:absolute;left:60px;top:40px'><script>addEventListener('keydown',e=>{document.title+={x:'x',Enter:'e',v:'v',q:'q'}[e.key]||''})</script>"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
def title(h): b = ctypes.create_unicode_buffer(4000); u.GetWindowTextW(t.HWND(h), b, 4000); return b.value
def heard(h, letter): return title(h).split(" - ")[0][5:].count(letter)
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def process(h): p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); return p.value, k.OpenProcess(0x1F0FFF, False, p.value)
subprocess.run(["clip"], input=b"z", check=True)
Q = 0x51; KEYS = {"x": ("x", [0x58], "x"), "Return": ("enter", [0x0D], "e"), "Ctrl+V": ("ctrl+v", [0x11, 0x56], "v")}
def main(name, exe):
    b = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--window-size=640,440", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 20
    while not windows() and time.time() < end: time.sleep(.1)
    window = windows()[0]; time.sleep(1.5); pid, browser = process(window); person = clicks.Person(); time.sleep(1); _, theirs = process(person.window)
    def got(since): return [(s["what"], s["value"]) for s in list(person.said) if s["what"] in ("key", "up") and s["at"] >= since]
    def held(since): return [s["value"][2] for s in list(person.said) if s["what"] == "mouse" and s["at"] >= since and s["value"][2]]
    bad = []; c = start(full=True); a = str(pid); c.look(a); c.act(a, ("click", "Field")); began = time.time()
    for way in ("our give-back", "their click"):
        for key, (chord, codes, letter) in KEYS.items():
            for case in ("quiet", "they type", "their app stalls", "the browser stalls"):
                sent = page = typed = 0; wrong, stuck, words = [], [], {}
                for n in range(8):
                    person.front(); time.sleep(.35); was, since, on = heard(window, letter), time.time(), [True]
                    def types():
                        # From the moment that the browser has the front until a little after it has gone.
                        end = time.time() + 3
                        while u.GetForegroundWindow() != window and on[0] and time.time() < end: time.sleep(0)
                        last = time.time()
                        while time.time() - last < .04:
                            if u.GetForegroundWindow() == window: last = time.time()
                            u.keybd_event(Q, 0, 0, 0); u.keybd_event(Q, 0, 2, 0); time.sleep(.002)
                            if time.time() - since > 3: break
                    if way == "our give-back":
                        hands = threading.Thread(target=types); case == "they type" and hands.start()
                        if case == "their app stalls": nt.NtSuspendProcess(theirs)
                        if case == "the browser stalls":
                            def stall():
                                while u.GetForegroundWindow() != window and on[0]: time.sleep(0)
                                nt.NtSuspendProcess(browser); time.sleep(.06); nt.NtResumeProcess(browser)
                            eyes = threading.Thread(target=stall); eyes.start()
                        ok, out, _ = c.act(a, ("press", chord)); on[0] = False; went = "SENT" in out or "1 confirmed" in out
                        line = (out.splitlines() + ["", ""])[1][:110]; words[line] = words.get(line, 0) + 1
                    else:
                        [u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(250, 32); time.sleep(.12)
                        if u.GetForegroundWindow() != window: print("  the browser didn't come", n, flush=True); continue
                        since = time.time(); hands = threading.Thread(target=types)
                        if case == "their app stalls": nt.NtSuspendProcess(theirs)
                        if case == "the browser stalls": nt.NtSuspendProcess(browser)
                        for code in codes: u.keybd_event(code, 0, 0, 0)
                        for code in reversed(codes): u.keybd_event(code, 0, 2, 0)
                        case == "they type" and hands.start(); clicks.click(985, 685); went = True
                    time.sleep(.1); case == "their app stalls" and nt.NtResumeProcess(theirs); case == "the browser stalls" and way != "our give-back" and nt.NtResumeProcess(browser)
                    if case == "the browser stalls" and way == "our give-back": eyes.join()
                    if case == "they type" and hands.ident: hands.join()
                    time.sleep(.2); mark = time.time(); clicks.click(985, 685); time.sleep(.1)
                    all_ = got(since); mine = [g for g in all_ if g[1] != Q]; sent += went; page += heard(window, letter) - was; typed += len(all_) - len(mine)
                    if mine: wrong.append((n, mine))
                    if h := held(mark): stuck.append((n, h))
                print(f"RESULT {name}, {way}, {key}, {case}: {sent} of 8 sent, the page got {page}, the person's app got {len(wrong)} {wrong}, held there after {stuck}, their own {typed} {words}", flush=True)
                # A case that sent nothing has tested nothing, and so has one in which they were to type and didn't.
                if not sent or case == "they type" and not typed: bad.append(f"{way}, {key}, {case}: tested nothing")
                if wrong or stuck: bad.append(f"{way}, {key}, {case}: landed in theirs")
    person.front(); time.sleep(.3); since = time.time(); u.keybd_event(0x58, 0, 0, 0); u.keybd_event(0x58, 0, 2, 0); time.sleep(.3); own = got(since); own or bad.append("its own key isn't written down"); print("CHECK its own key is written down:", own, flush=True)
    u.keybd_event(0x11, 0, 0, 0); since = time.time(); clicks.click(985, 685); time.sleep(.2); u.keybd_event(0x11, 0, 2, 0); own = held(since); own or bad.append("a held Ctrl isn't seen"); print("CHECK a held Ctrl is seen:", own, round(time.time() - began), "s", flush=True)
    person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True); print("RESULT bad:", bad, flush=True); os._exit(bool(bad))
