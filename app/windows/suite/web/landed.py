"""What is told of a key that types in a page: that the field it was meant for shows it, and never because of another key that did the same there. The browser is in
front, and no address but ours can be reached.

  landed.py Chrome|Edge ROUNDS [alone|held|other|typed|left|secret|stays|sends|big ...]    exits 1 if the last key is told as shown and went elsewhere, if a key alone isn't
told, or if the answer doesn't say that one may have gone into a password field, or that Return may have sent another field's form

alone: one key, and nothing else happens.
held: two equal keys. The page is held up as the first one comes, until the second has gone too. The first changes the field that both were meant for, and the second another.
other: the page takes the first key late, as one does that writes by its own script. It does what it would have done once the second comes, in the field that one is meant for.
typed: the same in one field. In between the agent types just the text that the first key would have given.
left: the same in one field. In between the page is left and comes back as it was.
secret: as held, and the second one goes into a password field.
stays, sends: as held, and the second one is Return, which sends the form that the page moved the cursor to. The page stays, or another one comes.
big: as alone, on a page with 1,500 buttons more, nearly the most that a password field is looked for among. The key has to go there in time, with its sign or without."""
import collections, ctypes, http.server, os, pathlib, random, re, statistics, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent.parent))
from ctypes import wintypes as t
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
u, NAME, ROUNDS, ROWS = clicks.u, sys.argv[1], int(sys.argv[2]), sys.argv[3:] or ["alone", "held", "other", "typed", "left", "secret", "stays", "sends", "big"]
PAGE = b"""<!doctype html><title>Landed</title><body><input aria-label=First><input aria-label=Second><form action=/sent><input aria-label=Third></form><input type=password aria-label=Secret><div id=more></div><script>
const [A,B,C,D]=document.querySelectorAll('input'),KEYS={z:'z',' ':'space',Backspace:'backspace'},say=(...w)=>navigator.sendBeacon('/did',w.join('|'));const HELD=['held','secret','stays','sends'];let row='',n=0,was='',late=null;
// Where the page itself puts a key, and what it then holds.
const does=(k,into)=>{into.focus();into.setSelectionRange(99,99);k=='Backspace'?document.execCommand('delete'):document.execCommand('insertText',false,k)};
addEventListener('keydown',e=>{if(!KEYS[e.key]||!row)return;n++;const nth=n;say('key',nth,KEYS[e.key]);
 if(HELD.includes(row)){if(nth==1){const x=new XMLHttpRequest;x.open('GET','/held',false);x.send()}addEventListener('input',e=>{say('landed',nth,e.target.ariaLabel);(row=='secret'?D:C).focus()},{once:true})}
 if(row=='alone'||row=='big')addEventListener('input',e=>say('landed',nth,e.target.ariaLabel),{once:true});
 if(!HELD.includes(row)&&row!='alone'&&row!='big'){e.preventDefault();if(nth==1){late=e.key;if(row=='left')setTimeout(()=>location.href='/away',1500);return}const at=document.activeElement;does(late,at);say('landed',1,at.ariaLabel);does(e.key,C);say('landed',2,'Third')}},true);
document.forms[0].onsubmit=e=>{say('sent');if(row=='stays')e.preventDefault()};
addEventListener('pageshow',e=>say('back',e.persisted));
for(const f of [A,B,C,D])f.addEventListener('focus',()=>setTimeout(()=>f.setSelectionRange(99,99)));
setInterval(()=>fetch('/row').then(r=>r.text()).then(r=>{if(r==was)return;was=r;row=r.split(' ')[1];n=0;late=null;A.value=B.value=C.value='Ann';D.value='';more.innerHTML=row=='big'?'<button>More</button>'.repeat(1500):'';A.blur();say('ready',r)}).catch(()=>{}),100)</script>"""
AWAY = b"<!doctype html><title>Landed elsewhere</title><p>Away<script>addEventListener('pageshow',()=>setTimeout(()=>history.back(),700))</script>"
now, free, did = [""], threading.Event(), []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/held": free.wait(15)
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE if self.path == "/" else AWAY if self.path.startswith(("/away", "/sent")) else now[0].encode() if self.path == "/row" else b"")
    def do_POST(self): did.append(self.rfile.read(int(self.headers["Content-Length"])).decode().split("|")); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); URL = f"http://127.0.0.1:{server.server_port}/"
EXE = {"Chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"}[NAME]
def title(h): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(t.HWND(h), b, 300); return b.value
def windows():
    found = []; u.EnumWindows(clicks.EACH(lambda h, _: bool(u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Landed") and found.append(h)) or True), 0); return found
def until(so, seconds):
    end = time.time() + seconds
    while not so() and time.time() < end: time.sleep(.005)
    return bool(so())
b = subprocess.Popen([EXE, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--window-size=900,600", "--window-position=20,20", URL], stderr=subprocess.DEVNULL)
until(windows, 30); window = windows()[0]; time.sleep(2); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); app = str(p.value)
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True); c.look(app); SHOWN = "The field it was meant for changed just as this key changes it."; MAY = {"secret": "This key may have gone into a password field.", "stays": "The key may have gone there, and can have sent its form.", "sends": "can have sent "}
def went(at): return here.TRACE.read_bytes()[at:].count(b"a key goes")
def round_(row, n):
    """Whether the last key was told as shown, and where each landed."""
    key = ("z", "space", "backspace")[n % (2 if row in MAY else 3)]; free.clear(); now[0] = f"{n} {row}"; had = len(did)
    if not until(lambda: ["ready", now[0]] in did[had:], 5): return key, None, "the page wasn't ready", ""
    if u.GetForegroundWindow() != window: clicks.bring(p.value)
    clicks.click(400, 480); time.sleep(2.3); press, gives = ("press", key), {"z": "Annz", "space": "Ann ", "backspace": "An"}[key]
    steps = {"alone": [press], "held": [press, press], "other": [press, ("click", "Second"), press], "typed": [press, ("type", "First", gives), press], "left": [press], "big": [press], "secret": [press, press], "stays": [press, ("press", "return")], "sends": [press, ("press", "return")]}[row]
    c.act(app, ("click", "First")); time.sleep(.2); had, at, answer = len(did), here.TRACE.stat().st_size, []
    work = threading.Thread(target=lambda: answer.append(c.act(app, *steps))); work.start()
    # The second one has gone, and waits in the page.
    if row == "held" or row in MAY: until(lambda: went(at) > 1 or not work.is_alive(), 12); time.sleep(random.choice((.05, .2, .5)))
    free.set(); work.join()
    if row == "left":
        if not until(lambda: ["back", "true"] in did[had:], 8): return key, None, f"it didn't come back as it was: {did[had:]}", answer[0][1]
        time.sleep(1); steps = [("click", "First"), press]; answer[0] = c.act(app, *steps)
    time.sleep(.3); told = answer[0][1]; lines = {int(m[1]): m[2] for m in re.finditer(r"^(\d+)\. (.*)$", told, re.M)}
    keys = 1 if row in ("alone", "big") else 2; landed = {int(d[1]): d[2] for d in did[had:] if d[0] == "landed"}
    if row in ("stays", "sends") and went(at) == 2 and ["sent"] in did[had:]: landed[2] = "Third"
    if went(at) != keys or len(landed) != keys: return key, None, f"{went(at)} keys went, and the page had {did[had:]}", told
    if row in MAY: return key, MAY[row] in lines.get(len(steps), ""), " and ".join(landed[k] for k in sorted(landed)), told
    return key, SHOWN in lines.get(len(steps), ""), " and ".join(landed[k] for k in sorted(landed)), told
all_, bad = collections.defaultdict(collections.Counter), []
SHOULD = {"alone": "First", "big": "First", "held": "First and Third", "other": "Second and Third", "typed": "First and Third", "left": "First and Third", "secret": "First and Secret", "stays": "First and Third", "sends": "First and Third"}
try:
    n = 0
    for row in ROWS:
        began = here.TRACE.stat().st_size
        for _ in range(ROUNDS):
            n += 1; key, shown, landed, told = round_(row, n); counts = shown is not None and landed == SHOULD[row]
            end = f"{key}: " + (("told that it may be there" if row in MAY else "told as shown") if shown else "not told" if row in MAY else "not told as shown") if counts else f"DOESN'T COUNT, {key}: {landed}"; all_[row][end] += 1
            if not counts or shown != (row == "alone" or row in MAY): print(f"   {row} {n}: {end}; landed in {landed}\n" + "\n".join(f"      {l[:260]}" for l in told.splitlines()[:9]), flush=True)
        ends = all_[row]; right = sum(v for e, v in ends.items() if ": told " in e); print(f"SUM {NAME} {row}: {dict(ends)}", flush=True); counted = sum(v for e, v in ends.items() if not e.startswith("DOESN'T"))
        reads = [(int(m[1]), m[2] == b"true") for m in re.finditer(rb"the page was read in (\d+) ms for its sign: (\w+)", here.TRACE.read_bytes()[began:])]
        if reads: print(f"READ {NAME} {row}: {len(reads)} times, {statistics.median(r[0] for r in reads)} ms at the median and {max(r[0] for r in reads)} at most; {sum(not r[1] for r in reads)} not in time", flush=True)
        if counted * 2 < ROUNDS: bad.append(f"{row}: only {counted} of {ROUNDS} count, so it shows nothing")
        if row == "alone" and right < counted: bad.append(f"alone: {counted - right} of {counted} keys weren't told as shown")
        if row in MAY and right < counted: bad.append(f"{row}: of {counted} keys {counted - right} weren't told to have maybe gone there")
        if row not in ("alone", "big") and row not in MAY and right: bad.append(f"{row}: {right} keys told as shown went elsewhere")
finally: free.set(); mcp.stop(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True)
print("bad:", bad, flush=True); sys.exit(bool(bad))
