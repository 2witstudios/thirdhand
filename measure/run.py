"""A page that goes through frames and redirects by itself, while `addresses` writes down what UI Automation says."""
import http.server, os, pathlib, shutil, subprocess, sys, tempfile, threading, time
ROOT = pathlib.Path(__file__).resolve().parent.parent; said = threading.Lock()
def say(text):
    with said: print(f"{round(time.time() * 1000)} PAGE {text}", flush=True)
START = """<title>Start</title><button>in start</button>
<iframe title="same" src="/frame?same" height=60></iframe><iframe title="cross" src="http://localhost:PORT/frame?cross" height=60></iframe>
<iframe title="nested" src="http://localhost:PORT/nest" height=90></iframe>
<iframe title="srcdoc" srcdoc="<button>in srcdoc</button>" height=60></iframe><iframe title="sandbox" sandbox src="/frame?sandbox" height=60></iframe>
<iframe title="blank" id=blank height=60></iframe><iframe title="data" src="data:text/html,<button>in data</button>" height=60></iframe><iframe title="blob" id=blob height=60></iframe>
<script>
const say = t => fetch("/say?" + encodeURIComponent(t)), at = (s, what, f) => setTimeout(() => { say(what); f() }, s * 1000)
blank.contentDocument.body.innerHTML = "<button>in blank</button>"
blob.src = URL.createObjectURL(new Blob(["<button>in blob</button>"], { type: "text/html" }))
at(5, "pushState /pushed", () => history.pushState(0, "", "/pushed?token=1#part"))
at(7, "the cross frame goes to /slow by itself", () => document.querySelector("[title=cross]").src = "/slow")
at(13, "top goes to /slow", () => location = "/slow")
</script>"""
LANDED = """<title>Landed</title><button>in landed, first half</button>"""
REST = """<button>in landed, second half</button><script>if (top == self) { setTimeout(() => location = "/client", 3000) }</script>"""
CLIENT = """<title>Client</title><button>in client</button><script>setTimeout(() => location.replace("/end"), 600)</script>"""
END = """<title>End</title><button>in end</button><script>setTimeout(() => location = "http://u:p@127.0.0.1:PORT/named", 3000)</script>"""
NAMED = """<title>Named</title><button>in named</button><script>setTimeout(() => location = "http://127.0.0.1:9/closed", 3000)</script>"""
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.0"
    def log_message(self, *_): pass
    def go(self, to): say(f"302 {self.path} -> {to}"); self.send_response(302); self.send_header("Location", to); self.end_headers()
    def do_GET(self):
        port = self.server.server_port; path = self.path.split("?")[0]
        if path == "/say": say(__import__("urllib.parse").parse.unquote(self.path[5:])); self.send_response(204); self.end_headers(); return
        say(f"asked for {self.headers['Host'].split(':')[0]}{self.path}")
        if path == "/slow": time.sleep(1.2); return self.go(f"http://localhost:{port}/hop")
        if path == "/hop": time.sleep(1.2); return self.go(f"http://127.0.0.1:{port}/landed")
        body = {"/": START, "/frame": f"<button>in frame {self.path[7:]}</button>", "/nest": f'<button>in nest</button><iframe title="inner" src="http://127.0.0.1:{port}/frame?inner" height=50></iframe>',
                "/landed": LANDED, "/client": CLIENT, "/end": END, "/named": NAMED}.get(path)
        if body is None: self.send_response(404); self.end_headers(); return
        self.send_response(200); self.send_header("Content-Type", "text/html; charset=utf-8"); self.end_headers()
        self.wfile.write(body.replace("PORT", str(port)).encode())
        if path == "/landed": self.wfile.write(b" " * 4096); self.wfile.flush(); time.sleep(1.2); self.wfile.write(REST.encode()); say("the second half of /landed is out")
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{server.server_port}/"; profile = tempfile.mkdtemp(prefix="address-")
if sys.argv[1] == "chrome":
    exe = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], "Google/Chrome/Application/chrome.exe")).exists())
    app = subprocess.Popen([exe, f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", url])
else: app = subprocess.Popen([ROOT / "measure/electron/node_modules/electron/dist/electron.exe", ROOT / "measure/electron", url], stderr=subprocess.DEVNULL)
subprocess.run([ROOT / "target/release/examples/addresses.exe", "42"])
app.terminate(); app.wait(); time.sleep(1); shutil.rmtree(profile, ignore_errors=True)
