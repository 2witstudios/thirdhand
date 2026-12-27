"""A page with a list that changes when told to on stdin, in Chrome or Electron, printing what its app is told as popup/lists.swift does."""
import http.server, json, pathlib, queue, subprocess, sys, tempfile, threading
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path[:0] = [str(ROOT / "bench")]
import here
PAGE = """<!doctype html><meta charset=utf-8><title>Lists</title><label>Plan <span id=at></span></label><script>
const say = s => fetch('/said', {method: 'POST', body: s}); let list, stale
const make = names => { const was = list?.value; list.replaceChildren(...names.map(n => new Option(n))); if (names.includes(was)) list.value = was }
const fresh = () => { stale = false; list = document.createElement('select'); list.ariaLabel = 'Plan'; list.onchange = () => say('chosen ' + list.value)
  for (const k of ['mousedown', 'click', 'keydown', 'focus']) list.addEventListener(k, () => { if (stale) { stale = false; make(['Free', 'Crew', 'Enterprise']) } }); make(['Free', 'Team', 'Enterprise']); at.replaceChildren(list) }
const names = () => [...list.options].map(o => o.text), team = () => [...list.options].find(o => o.text === 'Team')
const does = { reset: fresh, add: () => list.add(new Option('Starter'), 1), remove: () => team().remove(), rename: () => { team().text = 'Crew' }, reorder: () => list.prepend(team()),
  rebuild: () => make(['Free', 'Enterprise', 'Team']), disable: () => { team().disabled = true }, stale: () => { stale = true }, twice: () => list.add(new Option('Team')) }
fresh(); (async () => { for (;;) { const l = await (await fetch('/next')).text(); does[l]?.(); await say('done ' + l) } })()
</script>"""
told = queue.Queue()
class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_): pass
    def answer(self, body): self.send_response(200); self.send_header("Content-Type", "text/html; charset=utf-8"); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def do_GET(self): self.answer(told.get().encode() if self.path == "/next" else PAGE.encode())
    def do_POST(self): print(self.rfile.read(int(self.headers["Content-Length"])).decode(), flush=True); self.answer(b"")
server = here.Pages(("127.0.0.1", 0), Page); threading.Thread(target=server.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{server.server_port}/"; profile = tempfile.mkdtemp(prefix="proof-")
if sys.argv[1] == "web":
    import time
    pid, back = here.chrome_up(profile, url)
    for _ in range(100):
        try: print("pid", pid(), flush=True); break
        except StopIteration: time.sleep(.1)
    time.sleep(1); back()
else:
    main = pathlib.Path(profile, "main.js"); (main.parent / "package.json").write_text(json.dumps({"name": "lists", "main": "main.js"}))
    main.write_text(f"const {{app, BrowserWindow}} = require('electron'); app.setPath('userData', {json.dumps(profile + '/data')}); app.whenReady().then(() => {{ const w = new BrowserWindow({{x: 80, y: 80, width: 480, height: 400, show: false}}); w.loadURL({json.dumps(url)}); w.showInactive() }})")
    print("pid", subprocess.Popen([ROOT / "proof/apps/electron/node_modules/electron/dist/Electron.app/Contents/MacOS/Electron", main.parent], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).pid, flush=True)
for line in sys.stdin: told.put(line.strip())
subprocess.run(["pkill", "-f", profile])
