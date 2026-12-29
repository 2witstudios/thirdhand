"""Keys from behind into a page of an app built on Chromium, with the person in another app. An app that is Chromium through and through
(Electron) loses them, so none may be sent and the front isn't lent. One that only shows a page inside its own window (WebView2) gets each.
The page tells the test's server every key it hears. usage: chromium.py electron <electron.exe> | webview. Takes the mouse."""
import ctypes, http.server, io, os, pathlib, shutil, subprocess, sys, tempfile, threading, time, urllib.request, zipfile
from ctypes import wintypes as t
import clicks, mcp
u, name = clicks.u, sys.argv[1]; bad, page, asked = [], [], []
PAGE = b"<title>Keys1</title><body><input aria-label=Field value=words style='position:absolute;left:60px;top:40px'><button style='position:absolute;left:60px;top:120px' onclick=\"navigator.sendBeacon('/key','pressed')\">Go on</button><script>addEventListener('keydown',e=>navigator.sendBeacon('/key',e.key))</script>"
MAIN = "const {app,BrowserWindow}=require('electron');app.whenReady().then(()=>new BrowserWindow({x:20,y:20,width:640,height:440}).loadURL(process.argv[process.argv.length-1]))"
HOST = r"""param($to); $ErrorActionPreference = 'Stop'; Set-Location $to
Add-Type -OutputAssembly "$to/Host.exe" -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing, "$to/Microsoft.Web.WebView2.WinForms.dll", "$to/Microsoft.Web.WebView2.Core.dll" -TypeDefinition @'
using System; using System.Windows.Forms; using Microsoft.Web.WebView2.WinForms;
public class Host : Form { [STAThread] public static void Main(string[] a) {
  Host f = new Host(); f.Text = "Keys1 host"; f.StartPosition = FormStartPosition.Manual; f.SetBounds(20, 20, 640, 440);
  WebView2 w = new WebView2(); w.Dock = DockStyle.Fill; f.Controls.Add(w); w.CoreWebView2InitializationCompleted += (s, e) => f.Text += e.IsSuccess ? " began" : " " + e.InitializationException.Message;
  w.NavigationCompleted += (s, e) => f.Text += " " + e.WebErrorStatus; w.Source = new Uri(a[0]); Application.Run(f); } }
'@
"""
PACKAGE = "https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2/1.0.4443.33"
def host(at):
    """Builds the app that shows the page in WebView2. Without the module path that PowerShell 7 leaves to what it starts: its modules don't fit."""
    zipfile.ZipFile(io.BytesIO(urllib.request.urlopen(PACKAGE, timeout=60).read())).extractall(at / "p")
    for f in sorted((at / "p/lib").glob("net4*"))[0].glob("*.dll"): shutil.copy(f, at)
    shutil.copytree(at / "p/runtimes", at / "runtimes"); (at / "host.ps1").write_text(HOST)
    subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", at / "host.ps1", at], check=True, env={k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}); return at / "Host.exe"
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): asked.append(self.path); self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def do_POST(self): page.append((time.time(), self.rfile.read(int(self.headers["Content-Length"])).decode())); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
def text(call, h): b = ctypes.create_unicode_buffer(400); call(t.HWND(h), b, 400); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and text(u.GetWindowTextW, h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def check(ok, what): print("ok    " if ok else "FAILED", what, flush=True); ok or bad.append(what)
def tap(*keys): [u.keybd_event(k, 0, 0, 0) for k in keys]; [u.keybd_event(k, 0, 2, 0) for k in reversed(keys)]

at = pathlib.Path(tempfile.mkdtemp()).resolve()  # by its long name
if name == "electron": (at / "main.js").write_text(MAIN); (at / "package.json").write_text('{"name":"keys","main":"main.js"}'); run = [str(pathlib.Path(sys.argv[2]).resolve()), str(at)]
else: run = [str(host(at))]
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
subprocess.run(["clip"], input=b"z", check=True); subprocess.Popen([*run, f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 40
while not windows() and time.time() < end: time.sleep(.1)
window = windows()[0]; kind = text(u.GetClassNameW, window); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); app = str(p.value); end = time.time() + 40
while not asked and time.time() < end: time.sleep(.1)
time.sleep(3); check("/" in asked, f"{name} asked for the page; its window is called {text(u.GetWindowTextW, window)!r}")
check(kind.startswith("Chrome_WidgetWin") == (name == "electron"), f"{name}'s window is of the class {kind!r}")
person = clicks.Person(); time.sleep(1); KEYS = {"x": (0x58, "x"), "enter": (0x0D, "Enter"), "escape": (0x1B, "Escape"), "down": (0x28, "ArrowDown"), "ctrl+v": (0x56, "v")}
def heard(since, letter): return len([1 for when, k in page if when >= since and k == letter])
# First that the page hears each key at all, with the app in front and staying there.
[u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(300, 300); time.sleep(.5)
# WebView2 can stand still for a moment after it began: a key was heard after 850 ms (run 52604673362), and thirdhand isn't running yet.
hears = []
for key, (code, letter) in KEYS.items():
    since = time.time(); tap(*([0x11, code] if "+" in key else [code]))
    while not heard(since, letter) and time.time() < since + 3: time.sleep(.01)
    took = round((time.time() - since) * 1000); time.sleep(.2)
    # The test pressed this itself, so a page that doesn't hear it says nothing of thirdhand, and no row with that key would show anything.
    if heard(since, letter) == 1: hears.append(key); print(f"ok     the page hears {key} with its app in front, after {took} ms", flush=True)
    else: print(f"NOT SHOWN: {key} was heard {heard(since, letter)} times in {took} ms, before thirdhand was started", flush=True)
check(len(hears) * 2 > len(KEYS), f"the page heard {len(hears)} of the {len(KEYS)} keys"); UNHEARD = [k for k in KEYS if k not in hears]; KEYS = {k: v for k, v in KEYS.items() if k in hears}
person.front(); time.sleep(2.5); agent = mcp.start(full=True)
# A page in sight is told and pressed, as the page itself says. A program that refuses every page would lose no key either.
person.front(); time.sleep(2.3); looks = [agent.look(app) for _ in range(5)]; told = sum('button "Go on"' in l[1] for l in looks); since = time.time(); answers = [agent.act(app, ("click", "Go on"))[1] for _ in range(5)]; time.sleep(.5)
check(told == 5 and heard(since, "pressed") == 5, f"a page in sight is told and can be pressed: told {told} of 5 times, pressed {heard(since, 'pressed')} of 5" + ("" if heard(since, "pressed") == 5 else answers[-1][:300]))
for k, l in enumerate(looks): 'button "Go on"' in l[1] or print(f"look {k}, {l[2]} ms, didn't tell it: {l[1][-700:]!r}", flush=True)
if sys.argv[-1] == "sight": KEYS = {}
for key, (_, letter) in KEYS.items():
    arrived, told, strayed, away = 0, [], 0, []
    person.front(); time.sleep(2.3); used, said, _ = agent.act(app, ("click", "Field")); check(used, f"a click from behind before {key}" + ("" if used else said[:300]))
    for _ in range(3):
        there = person.front(); time.sleep(.4); since, going = time.time(), True
        def watch():
            while going:
                if u.GetForegroundWindow() != person.window: away.append(1)
                time.sleep(.0005)
        eyes = threading.Thread(target=watch); eyes.start(); _, out, _ = agent.act(app, ("press", key)); time.sleep(.6); going = False; eyes.join()
        arrived += heard(since, letter); told.append("lose nearly every one" in out); strayed += sum(s["what"] == "key" and s["at"] >= since for s in list(person.said))
        there or bad.append("the person's window wasn't in front")
    seen = f"{arrived} of 3 arrived, refused {sum(told)} times, {strayed} in the person's window, the front {'was' if away else 'was never'} elsewhere"
    check(not strayed and (arrived == 0 and all(told) and not away if name == "electron" else arrived == 3 and not any(told)), f"{key} from behind: {seen}")
print("bad:", bad, "| keys that the page didn't hear, so nothing is shown of them:", UNHEARD or "none", flush=True); mcp.stop(); person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True); os._exit(bool(bad))
