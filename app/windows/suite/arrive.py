"""Whether a key of the agent's reaches a page from behind, and what becomes of the person's letters meanwhile. The page counts what it hears, and
the person's app what it gets. `arrive.py Chrome 0,2000,5000,10000 10 [types]`: the browser, how long the front stays in microseconds, tries for each
key, and whether the person types at a usual speed as soon as the browser is in front. Takes the mouse and the keyboard."""
import ctypes, http.server, json, os, pathlib, random, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks
from ctypes import wintypes as t
from mcp import start
u, page, bad = clicks.u, [], []; name, stays, tries, types = sys.argv[1], sys.argv[2].split(","), int(sys.argv[3]), "types" in sys.argv; random.seed(7)
PAGE = b"<title>Keys1</title><body><input autofocus aria-label=Field value=words style='position:absolute;left:60px;top:40px'><script>addEventListener('keydown',e=>navigator.sendBeacon('/key',JSON.stringify([e.key,document.activeElement.tagName])))</script>"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def do_POST(self): page.append([time.time(), *json.loads(self.rfile.read(int(self.headers["Content-Length"])))]); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
def title(h): b = ctypes.create_unicode_buffer(400); u.GetWindowTextW(t.HWND(h), b, 400); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
exe = {"Chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"}[name]
subprocess.run(["clip"], input=b"pasted", check=True)
b = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--window-size=640,440", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 20
while not windows() and time.time() < end: time.sleep(.1)
window = windows()[0]; time.sleep(1.5); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); a = str(p.value); person = clicks.Person(); time.sleep(1)
Q = 0x51; KEYS = {"x": "x", "enter": "Enter", "ctrl+v": "v", "escape": "Escape", "down": "ArrowDown"}
def middle(all_, part=.5): all_ = sorted(all_); return round(all_[int((len(all_) - 1) * part)], 1) if all_ else None
def lines(out): return [l for l in out.splitlines() if l[:2] == "1."]
for stay in stays:
    os.environ["THIRDHAND_STAYS"] = stay; c = start(full=True); c.look(a); total = {}
    for press, heard in KEYS.items():
        got, refused, lent, backs, theirs, astray, nowhere, told, said = 0, 0, [], [], 0, 0, 0, 0, {}
        for n in range(tries):
            if n == 0 or types: person.front(); time.sleep(2.2); c.act(a, ("click", "Field"))
            person.front(); time.sleep(.6); was, since, on, times, typed = len(page), time.time(), [True], [], []
            def watch():
                """When the browser came in front and went, and the person's letters: the first within a usual gap between two, then eleven a second."""
                while on[0] and u.GetForegroundWindow() != window: time.sleep(0)
                if not on[0]: return
                came = time.perf_counter(); next_ = came + random.random() * (lent[-1] / 1000 if lent else .03) if types else came + 9
                while u.GetForegroundWindow() == window and time.perf_counter() - came < 2 or types and len(typed) < 4:
                    now = time.perf_counter()
                    if now >= next_: u.keybd_event(Q, 0, 0, 0); typed.append((now, u.GetForegroundWindow() == window)); u.keybd_event(Q, 0, 2, 0); next_ = now + .09
                    if len(times) == 0 and u.GetForegroundWindow() != window: times.append(((time.perf_counter() - came) * 1000, time.perf_counter()))
                if not times: times.append(((time.perf_counter() - came) * 1000, time.perf_counter()))
            eyes = threading.Thread(target=watch); eyes.start(); ok, out, _ = c.act(a, ("press", press)); on[0] = False; eyes.join(); time.sleep(.35)
            here = [k[1] for k in page[was:]]; mine = here.count(heard); got += mine == 1; mine > 1 and bad.append(f"{press} came {mine} times"); refused += not ok; line = (lines(out) + [""])[0][:110]; said[line] = said.get(line, 0) + 1
            if times: lent.append(times[0][0])
            if typed:
                q = len([1 for s in list(person.said) if s["what"] == "key" and s["value"] == Q and s["at"] >= since]); on_page = here.count("q"); theirs += q; astray += on_page; nowhere += len(typed) - q - on_page
                told += on_page > 0 and "A key of the person's" in out
                if typed[0][1]: backs.append((times[0][1] - typed[0][0]) * 1000)
                hits = on_page > 0; total["tries with a letter on the page"] = total.get("tries with a letter on the page", 0) + hits
        print(f"RESULT {name}, stays {int(stay) / 1000} ms{', they type' if types else ''}, {press}: {got} of {tries} arrived, {refused} refused; in front {middle(lent)} ms, 9 of 10 under {middle(lent, .9)}, most {middle(lent, 1)}; their letters: {theirs} in their app, {astray} on the page, {nowhere} nowhere; told {told}; from their first key to the front back {middle(backs)} ms, most {middle(backs, 1)}, {len(backs)} times; {said}", flush=True)
        for what, one in (("arrived", got), ("tries", tries), ("refused", refused), ("astray", astray), ("told", told), ("nowhere", nowhere)): total[what] = total.get(what, 0) + one
    print(f"TOTAL {name}, stays {int(stay) / 1000} ms{', they type' if types else ''}: {total}", flush=True)
    if "must" in sys.argv and (total["arrived"] < .99 * total["tries"] or total["nowhere"]): bad.append(f"{stay}: {total}")
person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", a], capture_output=True); print("bad:", bad, flush=True); os._exit(bool(bad))
