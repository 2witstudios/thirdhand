"""Which programs built on Chromium lose a key of the agent's, with the front given back at once. The page tells the test's server each key it hears."""
import ctypes, http.server, json, pathlib, re, subprocess, sys, tempfile, threading, time
from ctypes import wintypes as t
sys.path.append(str(pathlib.Path(__file__).parent / "web")); import clicks; from mcp import start
u = clicks.u; name = sys.argv[1]; bad = []; page = []; ROOT = pathlib.Path(__file__).parents[3]
PAGE = b"<title>Keys1</title><body><input aria-label=Field value=words style='position:absolute;left:60px;top:40px'><script>addEventListener('keydown',e=>navigator.sendBeacon('/key',e.key))</script>"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def do_POST(self): page.append((time.time(), self.rfile.read(int(self.headers["Content-Length"])).decode())); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); url = f"http://127.0.0.1:{server.server_port}/"
def title(h): b = ctypes.create_unicode_buffer(400); u.GetWindowTextW(t.HWND(h), b, 400); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
flags = [f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--window-size=640,440", "--window-position=20,20"]
run = {"Chrome": [r"C:\Program Files\Google\Chrome\Application\chrome.exe", *flags], "Edge": [r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", *flags], "electron": [str(ROOT / "probe/electron/node_modules/electron/dist/electron.exe"), str(ROOT / "probe/electron")], "webview": [str(ROOT / "probe/host/Host.exe")]}[name]
subprocess.run(["clip"], input=b"z", check=True); b = subprocess.Popen([*run, url], stderr=subprocess.DEVNULL); end = time.time() + 40
while not windows() and time.time() < end: time.sleep(.1)
window = windows()[0]; time.sleep(4); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); a = str(p.value); person = clicks.Person(); time.sleep(1)
KEYS = {"x": (0x58, "x"), "enter": (0x0D, "Enter"), "escape": (0x1B, "Escape"), "down": (0x28, "ArrowDown"), "ctrl+v": (0x56, "v")}
def heard(since, letter): return len([1 for at, k in page if at >= since and k == letter])
def tap(*keys): [u.keybd_event(k, 0, 0, 0) for k in keys]; [u.keybd_event(k, 0, 2, 0) for k in reversed(keys)]
# The counter first: the program in front and staying there, one of each.
[u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(300, 300); time.sleep(.5)
for key, (vk, letter) in KEYS.items(): since = time.time(); tap(*([0x11, vk] if key.startswith("ctrl") else [vk])); time.sleep(.4); n = heard(since, letter); print(f"CHECK {name} left in front, one {key}: heard {n}", flush=True); n == 1 or bad.append(f"VOID {key}")
person.front(); time.sleep(2.5); c = start(full=True); print("LOOK", c.look(a)[1][:900].replace("\n", " / "), flush=True)
for key, (vk, letter) in KEYS.items():
    got, late, said, front = 0, 0, {}, 0; person.front(); time.sleep(2.3); one = c.act(a, ("click", "Field"))[1]
    for n in range(15):
        person.front(); time.sleep(.4); since = time.time(); _, out, _ = c.act(a, ("press", key)); time.sleep(.4); h = heard(since, letter); got += h > 0; front += u.GetForegroundWindow() == person.window; time.sleep(.3); late += heard(since, letter) > h
        line = next((l for l in out.splitlines() if l.startswith("1. ")), out[:120])[:170]; said[line] = said.get(line, 0) + 1
    print(f"FAMILY {name}, {key}: {got} of 15 arrived, {late} late, theirs in front again {front}; {said}", flush=True)
if name in ("Chrome", "Edge"):
    def tabs(): return len(re.findall(r'\] tab "', c.look(a)[1]))
    c.act(a, ("click", "Field")); got, said = 0, {}
    for n in range(15):
        person.front(); time.sleep(.4); was = tabs(); _, out, _ = c.act(a, ("press", "ctrl+t")); time.sleep(1); got += tabs() > was
        line = next((l for l in out.splitlines() if l.startswith("1. ")), out[:120])[:170]; said[line] = said.get(line, 0) + 1
        if n == 0: print("LOOK tabs", tabs(), c.look(a)[1][:600].replace("\n", " / "), flush=True)
        c.act(a, ("click", "Field") if 'Field' in out else ("click", "Address and search bar"))
    print(f"FAMILY {name}, ctrl+t: {got} of 15 opened a tab; {said}", flush=True)
    got, said = 0, {}; bar = lambda: (re.findall(r'"Address and search bar" = "([^"\n]*)"', c.look(a)[1]) or [""])[0]
    for n in range(15):
        person.front(); time.sleep(.4); one = c.act(a, ("type", "Address and search bar", f"w{n}"))[1]; person.front(); time.sleep(.4); was = bar(); _, out, _ = c.act(a, ("press", "x")); time.sleep(.5); now = bar(); got += now != was and "x" in now
        line = next((l for l in out.splitlines() if l.startswith("1. ")), out[:120])[:170]; said[line] = said.get(line, 0) + 1
    print(f"FAMILY {name}, x in the address bar the agent used: {got} of 15 arrived, last {was!r} then {now!r}; {said}", flush=True)
print("RESULT bad:", bad, flush=True); person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", a], capture_output=True); import os; os._exit(bool(bad))
