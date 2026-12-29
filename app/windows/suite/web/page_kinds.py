"""A trial: which ordinary pages are told as "a website that can't be told", by main's program and by ours, each with one step. Takes the mouse and the keys.
  page_kinds.py chrome|edge"""
from drawing import *
import collections, http.server
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent)); import clicks
BROWSER = sys.argv[1]; HIT = "<script>const hit=w=>fetch('/',{method:'POST',body:w})</script>"
INNER = HIT + "<title>In</title><p>Inner words</p><button onclick=\"hit('inner')\">Inner button</button>"
def frame(host, path): return f'<iframe title=Frame width=500 height=220 src="http://{host}:PORT/{path}"></iframe>'
def pdf():
    text = b"BT /F1 24 Tf 40 100 Td (Invoice words) Tj ET"
    parts = [b"<</Type/Catalog/Pages 2 0 R>>", b"<</Type/Pages/Kids[3 0 R]/Count 1>>", b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 400 200]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>",
             b"<</Length %d>>stream\n%s\nendstream" % (len(text), text), b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>"]
    out, at = b"%PDF-1.4\n", []
    for i, p in enumerate(parts, 1): at.append(len(out)); out += b"%d 0 obj%s endobj\n" % (i, p)
    x = len(out); return out + b"xref\n0 6\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % a for a in at) + b"trailer<</Size 6/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF" % x
PAGES = {
 "select": "<label>Fruit <select onchange=\"hit(value)\"><option>Apple<option>Pear<option>Plum</select></label>",
 "datalist": "<label>City <input list=c oninput=\"hit('typed '+value)\"></label><datalist id=c><option value=Oslo><option value=Olso></datalist>",
 "date": "<label>Day <input type=date value=2026-05-05 onchange=\"hit(value)\"></label>",
 "color": "<label>Tint <input type=color onchange=\"hit(value)\"></label>",
 "video": "<video controls width=400 height=200></video><button onclick=\"hit('beside')\">Beside</button>",
 "three-frames": frame("localhost", "middle"), "middle": "<p>Middle words</p>" + frame("a.localhost", "in"), "in": INNER,
 "object": '<object type="text/html" width=400 height=200 data="http://localhost:PORT/in"></object>',
 "sandboxed": '<iframe sandbox="allow-scripts" title=Frame src="http://127.0.0.1:PORT/in"></iframe>',
 "written": "<iframe title=Frame></iframe><script>const d=document.querySelector('iframe').contentDocument;d.write('<p>Inner words</p><button>Inner button</button>');d.close();d.querySelector('button').onclick=()=>hit('inner')</script>",
 "dialog-document": "<div role=dialog aria-modal=true aria-label=Ask><div role=document><p>Sure?</p><button onclick=\"hit('yes')\">Yes please</button></div></div>",
 "document-in-document": "<div role=document><p>First</p><button onclick=\"hit('between')\">Between</button><div role=document><p>Second</p><button onclick=\"hit('deep')\">Deep</button></div></div>",
 "document-in-frame": '<iframe title=Frame src="http://localhost:PORT/document-in-document"></iframe>',
 "application": "<div role=application aria-label=App><button onclick=\"hit('app')\">In app</button></div>",
 "pdf-in-iframe": '<p>Around</p><iframe title=Frame src="/a.pdf" width=600 height=300></iframe>', "pdf-in-embed": '<p>Around</p><embed src="/a.pdf" type="application/pdf" width=600 height=300>',
}
heard = []
class S(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_POST(self): heard.append(self.rfile.read(int(self.headers["Content-Length"])).decode()); self.send_response(204); self.end_headers()
    def do_GET(self):
        name = self.path[1:]; ok = name == "a.pdf" or name in PAGES; self.send_response(200 if ok else 404); self.send_header("Content-Type", "application/pdf" if name == "a.pdf" else "text/html; charset=utf-8"); self.end_headers()
        if ok: self.wfile.write(pdf() if name == "a.pdf" else f"<!doctype html><title>Kind {name}</title>{HIT}{PAGES[name]}".replace("PORT", str(PORT)).encode())
server = http.server.ThreadingHTTPServer(("0.0.0.0", 0), S); PORT = server.server_port; threading.Thread(target=server.serve_forever, daemon=True).start()
def tap(*keys): [u.keybd_event(k, 0, 0, 0) for k in keys]; [u.keybd_event(k, 0, 2, 0) for k in reversed(keys)]; time.sleep(.15)
test = Page(BROWSER, "outer?none"); own = "edge" if BROWSER == "edge" else "chrome"
def front():
    [u.SetWindowPos(H(test.h), H(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(60 + 560, 60 + 14); time.sleep(.3); return u.GetForegroundWindow() == test.h
def go(address):
    """As a person goes there: by the address field."""
    if not front(): print("   the browser didn't come in front", flush=True)
    tap(0x1B); subprocess.run(["clip"], input=address.encode(), check=True); tap(0x11, 0x4C); tap(0x11, 0x56); tap(0x0D); time.sleep(4)
local = lambda name: f"http://127.0.0.1:{PORT}/{name}"
# kind: how to get there, what to do before the look, the steps, and what the page then says.
KINDS = {
 "select": (local("select"), None, [("choose", "Fruit", "Pear")], "Pear"),
 "select, open": (local("select"), "open", [("click", "Plum")], "Plum"),
 "datalist": (local("datalist"), None, [("type", "City", "O")], "typed O"),
 "datalist, open": (local("datalist"), "open", [("click", "Oslo")], "typed Oslo"),
 "date": (local("date"), "open", [("click", r'button "([^"]*\b12\b[^"]*)"')], "2026-05-12"),
 "color": (local("color"), "open", [], None),
 "video": (local("video"), None, [("click", "Beside")], "beside"),
 "frame in a frame, three websites": (local("three-frames"), None, [("click", "Inner button")], "inner"),
 "object": (local("object"), None, [("click", "Inner button")], "inner"),
 "sandboxed": (local("sandboxed"), None, [("click", "Inner button")], "inner"),
 "written by the page": (local("written"), None, [("click", "Inner button")], "inner"),
 "dialog with role document": (local("dialog-document"), None, [("click", "Yes please")], "yes"),
 "document in a document": (local("document-in-document"), None, [("click", "Between"), ("click", "Deep")], "deep"),
 "the same in a frame": (local("document-in-frame"), None, [("click", "Between"), ("click", "Deep")], "deep"),
 "application": (local("application"), None, [("click", "In app")], "app"),
 "PDF as the tab": (local("a.pdf"), None, [("click", r'button "([^"]*(?:[Zz]oom in|[Ff]it)[^"]*)"')], None),
 "PDF in an iframe": (local("pdf-in-iframe"), None, [("click", r'button "([^"]*(?:[Zz]oom in|[Ff]it)[^"]*)"')], None),
 "PDF in an embed": (local("pdf-in-embed"), None, [("click", r'button "([^"]*(?:[Zz]oom in|[Ff]it)[^"]*)"')], None),
 "settings": (f"{own}://settings", None, [("click", r'link "(Appearance|Languages|Accessibility|On startup)[^"]*"')], None),
 "version": (f"{own}://version", None, [], None), "history": (f"{own}://history", None, [], None), "downloads": (f"{own}://downloads", None, [], None),
 "new tab": (f"{own}://newtab", None, [("click", r'button "([^"]*(?:Customize|Search by voice|Page settings)[^"]*)"')], None),
 "developer tools": (local("select"), "tools", [("click", r'tab "(Network|Console|Sources)[^"]*"')], None),
}
RAW = pathlib.Path(__file__).with_name("raw.ps1")
def raw(): return [l[:230] for l in here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(RAW), str(test.h)).stdout.splitlines()]
def tell(kind, whose):
    where, before, steps, wants = KINDS[kind]; go(where)
    if before == "open": tap(0x09); time.sleep(.2); tap(0x12, 0x28); time.sleep(1)
    if before == "tools": tap(0x7B); time.sleep(6)
    seen = test.c.look(test.app)[1]; untold = seen.count("can't be told"); pages = [l.strip()[:150] for l in seen.splitlines() if re.search(r'\bpage\b.*"| on [\w.-]+|can\'t be told', l)]
    said, at = [], len(heard)
    for do, target, *more in steps:
        m = re.search(target, seen) if "(" in target else None
        if "(" in target and not m: said.append(f"nothing like {target} is told"); continue
        ok, out, _ = test.c.act(test.app, (do, m[1] if m else target, *more)); said.append("worked" if ok else out[:230].replace("\n", " / "))
        if before == "open" and not ok: break
    time.sleep(.6); arrived = heard[at:]
    many = len(re.findall(r"\[e\d+\]", seen)); right = "" if not wants else " AS WANTED" if wants in arrived else " NOT AS WANTED"
    print(f"SUM {kind} | {whose} | untold {untold} | controls {many} | steps {said} | page heard {arrived}{right}", flush=True)
    for l in pages[:12]: print("     ", l, flush=True)
    if whose == "main":
        tree = raw(); numbers = collections.Counter(re.search(r"number ([\d.-]+)", l)[1].rsplit(".", 1)[0] for l in tree if "number " in l); print("      frames by number:", dict(numbers), flush=True)
        for l in tree:
            if "RootWebArea" in l or "'Document" in l or "Document '" in l or "number -" in l or ".-1." in l: print("     ", l, flush=True)
    if before == "tools": front(); tap(0x7B); time.sleep(1)
    tap(0x1B)
def hidden():
    """Whose child a forged field is, with everything around it hidden and the cursor in it."""
    for how in ("forged-hidden", "forged-area-hidden", "forged-edit-hidden", "forged-area"):
        go(f"{test.w.url}outer?{how}"); front(); tap(0x1B); tree = raw()
        for l in tree: print("     ", how, l, flush=True)
        r = t.RECT(); u.GetWindowRect(H(test.h), ctypes.byref(r))
        # A person clicks into the frame, which lies under the heading and the button.
        for y in (240, 270, 300): clicks.click(r.left + 60, r.top + y); time.sleep(.3)
        cursor = here.sh("powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", """Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$w=[System.Windows.Automation.TreeWalker]::RawViewWalker; $e=[System.Windows.Automation.AutomationElement]::FocusedElement
while ($e) { $c=$e.Current; $p=$null; $t=$e.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern,[ref]$p); "$($c.ControlType.ProgrammaticName) id '$($c.AutomationId)' name '$($c.Name)' text $t number $($e.GetRuntimeId() -join '.')"; $e=$w.GetParent($e) }""").stdout
        for l in cursor.splitlines(): print("      CURSOR", how, l[:200], flush=True)
        seen = test.c.look(test.app)[1]; print("SUM forged", how, "is told as:", [l.strip()[:200] for l in seen.splitlines() if "Forbidden" in l or "RootWeb" in l or "localhost" in l or "can't be told" in l], flush=True)
ours = mcp.FULL
try:
    for whose, exe in (("ours", ours), ("main", ours.with_name("at-full-main.exe"))):
        mcp.stop(); mcp.FULL = exe; test.c = mcp.start(full=True)
        for kind in KINDS:
            try: tell(kind, whose)
            except Exception: traceback.print_exc(); print(f"SUM {kind} | {whose} | THE TRIAL ITSELF FAILED", flush=True)
        if whose == "ours": hidden()
finally: mcp.stop(); mcp.FULL = ours; test.w.close()
