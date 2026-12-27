"""The test page in a Chrome of its own, with an empty profile, so nobody's own browser is touched."""
import http.server, json, pathlib, subprocess, sys, tempfile, threading, time, shutil
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); from mcp import quiet
HERE = pathlib.Path(__file__).parent; CHROME = "/Applications/Google Chrome.app"
def info(app): return subprocess.run(["lsappinfo", "info", "-only", "bundlepath", app], capture_output=True, text=True).stdout.split("=")[-1].strip().strip('"')
class Web:
    def __init__(self):
        self.state = {}; web = self
        class H(http.server.BaseHTTPRequestHandler):
            def log_message(self, *a): pass
            def do_GET(self):
                ok = self.path == "/"; self.send_response(200 if ok else 404); self.send_header("Content-Type", "text/html"); self.end_headers()
                if ok: self.wfile.write((HERE / "page.html").read_bytes())
            def do_POST(self): web.state = json.loads(self.rfile.read(int(self.headers["Content-Length"]))); self.send_response(204); self.end_headers()
        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_port}/"; self.profile = tempfile.mkdtemp(prefix="thirdhand-chrome-")
        front = lambda: subprocess.run(["lsappinfo", "front"], capture_output=True, text=True).stdout.strip(); was = front(); name = info(was)
        if not quiet(): raise SystemExit("someone is using the Mac, and a new Chrome would come forward")
        subprocess.run(["open", "-g", "-n", "-a", CHROME, "--args", f"--user-data-dir={self.profile}", "--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync", self.url], timeout=30)
        end = time.time() + 20
        while not self.state and time.time() < end: time.sleep(.05)
        if not self.state: self.close(); raise SystemExit("the test Chrome didn't open")
        self.pid = next(int(l.split()[0]) for l in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines() if self.profile in l and "/MacOS/Google Chrome " in l)
        # A new Chrome brings itself forward: hand the front back, so the tests run behind it.
        subprocess.run(["open", name if name.endswith(".app") and "Chrome" not in name else "/System/Library/CoreServices/Finder.app"]); time.sleep(.6)
    def close(self):
        self.server.shutdown(); subprocess.run(["pkill", "-f", self.profile]); time.sleep(1); shutil.rmtree(self.profile, ignore_errors=True)
