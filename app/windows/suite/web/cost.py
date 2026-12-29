"""Trial: what the block of keys that weren't seen to land costs. Not for the product.
  cost.py Chrome|Edge typing|nav|sites      BUILT says which program"""
import collections, ctypes, http.server, os, pathlib, random, re, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent.parent))
from ctypes import wintypes as t
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
u, NAME, PART, WHO = clicks.u, sys.argv[1], sys.argv[2], os.environ.get("BUILT", "ours")[-8:]; SHOWN, PASSWORD = "The field it was meant for changed just as this key changes it.", "password field"
EXE = {"Chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"}[NAME]
PAGE = b"""<!doctype html><title>Landed</title><body><input aria-label=First size=60 autofocus><input aria-label=Upper size=20 oninput="this.value=this.value.toUpperCase()"><textarea aria-label=Notes rows=3 cols=60></textarea><div contenteditable role=textbox aria-label=Editor style="min-height:2em;border:1px solid"></div><script>
const doc=Math.random().toString(36).slice(2),say=(...w)=>navigator.sendBeacon('/did',[doc,Math.round(performance.timeOrigin+performance.now()),...w].join('|'));let row='',n=0,was=null;
addEventListener('keydown',e=>{if(e.ctrlKey||e.altKey||e.key=='Shift')return;n++;say('key',n,e.key,e.target.ariaLabel||e.target.tagName,Math.round(performance.timeOrigin+e.timeStamp));
 const ms=row=='slow300'?300:row=='slow1300'&&n%6==5?1300:0,end=performance.now()+ms;while(performance.now()<end);},true);
addEventListener('input',e=>say('input',n,e.target.ariaLabel,e.target.value==null?'':e.target.value.length),true);
say('open',location.pathname);
if(location.pathname=='/')setInterval(()=>fetch('/row').then(r=>r.text()).then(async r=>{if(r==was)return;const first=was==null;was=r;const w=r.split(' ');row=w[1]||'';n=0;for(const f of document.querySelectorAll('input,textarea'))f.value='';document.querySelector('div').textContent='';say('ready',r);
 if(row=='nav'&&!first){document.querySelector('input').focus();location.href='/next?'+w[2];setTimeout(()=>{say('held');const x=new XMLHttpRequest;x.open('GET','/held',false);x.send();say('freed')},+w[3])}}).catch(()=>{}),100)</script>"""
now, free, did = [""], threading.Event(), []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/held": free.wait(15)
        if self.path.startswith("/next"): time.sleep(int(self.path.split("?")[1]) / 1000)
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE if self.path == "/" or self.path.startswith("/next") else now[0].encode() if self.path == "/row" else b"")
    def do_POST(self): did.append(self.rfile.read(int(self.headers["Content-Length"])).decode().split("|")); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); URL = f"http://127.0.0.1:{server.server_port}/"
def title(h): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(t.HWND(h), b, 300); return b.value
def windows():
    found = []; u.EnumWindows(clicks.EACH(lambda h, _: bool(u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Landed") and found.append(h)) or True), 0); return found
def until(so, seconds):
    end = time.time() + seconds
    while not so() and time.time() < end: time.sleep(.005)
    return bool(so())
def opened():
    subprocess.Popen([EXE, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--window-size=900,600", "--window-position=20,20", URL], stderr=subprocess.DEVNULL)
    until(windows, 30); w = windows()[0]; time.sleep(2); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(w), ctypes.byref(p)); return w, p.value
said = lambda out: {int(m[1]): m[2] for m in re.finditer(r"^(\d+)\. (.*)$", out, re.M)}
def kind(k): return "letter" if len(k) == 1 and k.isalpha() else k if k in ("space", "backspace", "left", "return") else "capital" if k.startswith("shift+") else "digit or sign"
def typing():
    """Text as an agent writes it, one key at a time. How many keys that landed where they were meant to are told so?"""
    random.seed(7); w, pid = opened(); app = str(pid); c = mcp.start(full=True); c.look(app); table = collections.defaultdict(collections.Counter); times = collections.defaultdict(list); deletions = collections.defaultdict(collections.Counter); n = 0; at_ = collections.Counter()
    def text(count): return ["space" if x < .16 else "backspace" if x < .25 else "left" if x < .27 else "shift+" + random.choice("tas") if x < .30 else random.choice("0125.,-") if x < .34 else random.choice("eeeeetttaaaooiinnsshhrrdlu") for x in (random.random() for _ in range(count))]
    try:
        for row, field, rounds in (("fast", "First", 5), ("fast", "Notes", 3), ("return", "Notes", 3), ("tab", "First", 3), ("paste", "First", 3), ("upper", "First", 3), ("long", "First", 1), ("long", "Notes", 1), ("long-return", "Notes", 1), ("long-return", "Notes", 1), ("long", "Notes", 1), ("long-upper", "First", 1), ("long-paste", "First", 1), ("editor", "First", 3), ("slow300", "First", 3), ("slow1300", "First", 5)):
            for _ in range(rounds):
                n += 1; now[0] = f"{n} {row}"
                if row.startswith("long"):
                    # What was never seen to land is kept for as long as thirdhand runs, so each long session has one of its own. The two with a Return type the same as the two without.
                    c = mcp.start(full=True); c.look(app); key = row, field; at_[key] += 1; random.seed(100 + at_[key]); print(f"   {row} {field}, session {at_[key]}: thirdhand was started anew, so no key is on its way as it begins", flush=True)
                # A page of its own for each round, as the block ends with the page.
                clicks.bring(pid); u.keybd_event(0x74, 0, 0, 0); u.keybd_event(0x74, 0, 2, 0); time.sleep(1.5); had = len(did); now[0] += " again"
                if not until(lambda: any(d[2:] == ["ready", now[0]] for d in did[had:]), 5): table[row, field]["the page wasn't ready"] += 1; continue
                clicks.click(450, 500); time.sleep(2.3); before = []
                if row == "editor": before = text(8); c.act(app, ("click", "Editor"), *[("press", k) for k in before])
                # One Return in the text, or a Tab that led here from the field before: how many deletions after it are still told?
                if row == "return": c.act(app, ("click", field), ("press", "e"), ("press", "enter"))
                if row == "tab": c.act(app, ("click", "First"), ("press", "tab"))
                if "paste" in row: subprocess.run("clip", input="zq", text=True); c.act(app, ("click", field), ("press", "ctrl+v"))
                # Letters that this field turns into capitals, so none of them gets a sign.
                if "upper" in row: c.act(app, ("click", "Upper"), ("press", "e"), ("press", "o"))
                if row == "long-return": c.act(app, ("click", field), ("press", "e"), ("press", "enter"))
                c.act(app, ("click", field)); had = len(did); index = 0
                for part in range(14 if row.startswith("long") else 3):
                    keys = text(8); ok, out, ms = c.act(app, *[("press", k) for k in keys]); lines = said(out); times[row, field].append((sum(SHOWN not in l for l in lines.values()), ms)); until(lambda: sum(d[2] == "key" for d in did[had:]) >= index + 8, 5); time.sleep(.1)
                    got = [d for d in did[had:] if d[2] == "key"][index:]; index += len(got)
                    for i, k in enumerate(keys):
                        line = lines.get(i + 1, "no line"); place = got[i][5] if i < len(got) else "nowhere"; told = "told" if SHOWN in line else "PASSWORD" if PASSWORD in line else "not told" if "SENT" in line else "not pressed: " + re.sub(r"\d+", "#", line)[:110]
                        table[row, field][kind(k), "meant field" if place == field else f"in {place}", told] += 1
                        if k == "backspace" and place == field: deletions[row, field]["first 3 calls" if part < 3 else "later", told] += 1
                    if n % 3 == 1 and part == 0: print(f"   {row} {field}: {keys} {ms} ms\n" + "\n".join("      " + l[:170] for l in out.splitlines()[:9]), flush=True)
    finally: mcp.stop(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True)
    for k, v in times.items(): print(f"TIMES {WHO} {NAME} {k}: of 8 keys so many weren't told, and the ms of the call: {sorted(v)}", flush=True)
    for k, v in deletions.items(): print(f"DELETIONS {WHO} {NAME} {k}: {sorted(v.items())}", flush=True)
    for (row, field), got in table.items():
        print(f"SUM typing {WHO} {NAME} {row} {field}:", flush=True)
        for k, v in sorted(got.items(), key=str): print(f"     {v:4}x {k}")
        right = {told: sum(v for k, v in got.items() if k[1:] == ("meant field", told) and k[0] not in ("left", "return")) for told in ("told", "not told")}; print(f"TOTAL typing {WHO} {NAME} {row} {field}: keys that type and landed right: {right}", flush=True)
def nav():
    """The page goes to its next one, and is held up as it does. Is a key that was sent before that ever taken by the next one?"""
    w, pid = opened(); all_ = collections.Counter(); n = 0; tap = lambda: (u.keybd_event(0x5A, 0, 0, 0), u.keybd_event(0x5A, 0, 2, 0))
    try:
        for n in range(1, 61):
            clicks.bring(pid); had = len(did); first = f"{n} nav {random.choice((0, 0, 50, 200, 500))} {random.choice((0, 0, 5, 20, 60, 150))}"; free.clear(); now[0] = first
            if not until(lambda: any(d[2] == "held" for d in did[had:]), 5): all_["wasn't held up"] += 1; free.set(); time.sleep(1); back(pid); continue
            time.sleep(.05); sent = []
            for _ in range(3): sent.append(time.time() * 1000); tap(); time.sleep(random.choice((.02, .15, .4)))
            time.sleep(random.choice((0, .02, .5))); let = time.time() * 1000; free.set()
            for _ in range(6): sent.append(time.time() * 1000); tap(); time.sleep(random.choice((0, .003, .01, .03)))
            until(lambda: any(d[2:4] == ["open", "/next"] for d in did[had:]), 5); time.sleep(.6); rows = did[had:]; new = next((d for d in rows if d[2:4] == ["open", "/next"]), None)
            if not new: all_["no next page"] += 1; back(pid); continue
            keys = [d for d in rows if d[2] == "key"]; old = [d for d in keys if d[0] != new[0]]; late = [d for d in keys if d[0] == new[0]]; early = [d for d in late if float(d[6]) < let - 30]
            made_before = [d for d in late if float(d[6]) < float(new[1])]
            held = sum(float(d[6]) < let - 30 for d in old); before = sum(s < let - 30 for s in sent); all_["held: sent"] += before; all_["held: in the page before"] += held; all_["held: nowhere"] += before - held - len(early)
            all_["rounds"] += 1; all_["keys in the page before"] += len(old); all_["keys in the next page"] += len(late); all_["keys nowhere"] += len(sent) - len(keys)
            all_["IN THE NEXT PAGE, SENT WHILE THE ONE BEFORE WAS HELD UP"] += len(early); all_["in the next page, sent before its script ran"] += len(made_before); all_["of these it had in its field"] += sum(d[5] == "First" for d in made_before)
            if early or n < 4: print(f"   nav {first}: let go at 0; keys sent {[round(s - let) for s in sent]}; {[(d[0] == new[0] and 'next' or 'before', d[2], round(float(d[1]) - let), *d[3:6]) for d in rows]}", flush=True)
            back(pid)
    finally: free.set(); subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
    print(f"SUM nav {NAME}: {dict(all_)}", flush=True)
def back(pid):
    """The first page again, by the person's Alt+Left. It is asked for anew."""
    now[0] = ""; had = len(did); clicks.bring(pid); clicks.click(450, 500)
    for k, up in ((0x12, 0), (0x25, 0), (0x25, 2), (0x12, 2)): u.keybd_event(k, 0, up, 0)
    until(lambda: any(d[2:4] == ["open", "/"] for d in did[had:]) or any(d[2] == "ready" for d in did[had:]), 5); time.sleep(.4)
SITES = """https://duckduckgo.com/ https://www.bing.com/ https://github.com/login https://pypi.org/ https://developer.mozilla.org/en-US/ https://docs.python.org/3/
https://archive.org/ https://www.openstreetmap.org/ https://news.ycombinator.com/login https://crates.io/ https://www.gutenberg.org/ https://html.duckduckgo.com/html/
https://www.google.com/ https://www.youtube.com/ https://www.npmjs.com/ https://docs.rs/ https://www.python.org/ https://www.w3schools.com/ https://gitlab.com/users/sign_in https://huggingface.co/models
https://learn.microsoft.com/en-us/search/ https://www.loc.gov/ https://www.nasa.gov/ https://www.ebay.com/ https://www.imdb.com/ https://hub.docker.com/search
https://www.bbc.co.uk/search https://stackoverflow.com/search https://www.goodreads.com/ https://openlibrary.org/ https://www.usa.gov/ https://www.rottentomatoes.com/ https://packagist.org/""".split()
ERRORS = re.compile(r"too many requests|access denied|forbidden|\b(?:403|404|429|50[0234])\b|error|just a moment|not found|blocked|can.t be reached|captcha", re.I)
def the_page(seen):
    lines = seen.splitlines(); at = next((i for i, l in enumerate(lines) if re.match(r" *(?:\[e\d+\] )?page \"", l)), None)
    if at is None: return "", ""
    deep = lambda l: len(l) - len(l.lstrip(" ")); end = next((i for i in range(at + 1, len(lines)) if lines[i].strip() and deep(lines[i]) <= deep(lines[at])), len(lines))
    return "\n".join(lines[at:end]), re.search(r'page "([^"]*)', lines[at])[1]
def sites():
    """The same few keys twice in the first field of ordinary pages. Nothing is ever sent off."""
    c = mcp.start(full=True); all_, by = collections.Counter(), collections.Counter(); KEYS = ["z", "space", "q", "backspace", "z", "space", "q", "backspace"]
    for url in SITES:
        p = subprocess.Popen([EXE, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url])
        try:
            time.sleep(7); clicks.bring(p.pid); time.sleep(3); inside, name = the_page(c.look(str(p.pid))[1])
            if not inside or ERRORS.search(name) or len(inside.splitlines()) < 40 and ERRORS.search(inside): all_["not the page"] += 1; continue
            field = re.search(r'\[(e\d+)\] (?:textfield|searchfield|combobox|textarea|textbox)[^\n]*', inside)
            if not field: all_["no field"] += 1; continue
            ok, out, ms = c.act(str(p.pid), ("click", field[1]), *[("press", k) for k in KEYS]); lines = said(out)
            ends = ["told" if SHOWN in (l := lines.get(i + 2, "")) else "PASSWORD" if PASSWORD in l else "not told" if "SENT" in l else "not pressed" for i in range(len(KEYS))]
            for i, (k, e) in enumerate(zip(KEYS, ends)): by[kind(k), "first time" if i < 4 else "second time", e] += 1
            all_["every key told" if set(ends) == {"told"} else "some told" if "told" in ends else "none told"] += 1; print(f"SITE {WHO} {url} ({name[:60]}; {len(re.findall(chr(91) + 'e[0-9]+' + chr(93), inside))} controls told): {field[0][:70]!r} {ends} {ms} ms" + ("" if set(ends) == {"told"} else f"; the click: {lines.get(1)}; {[l[:130] for l in lines.values()][-8:]}"), flush=True)
            if "told" not in ends:
                # A field for numbers takes no letters: does it tell a number?
                ok, out, ms = c.act(str(p.pid), ("click", field[1]), *[("press", k) for k in "1212"]); print(f"DIGITS {WHO} {url}: {ms} ms\n" + "\n".join("      " + l[:170] for l in out.splitlines()[:7]), flush=True)
        except Exception as e: all_[f"broke off: {type(e).__name__}"] += 1; print(url, repr(e)[:200], flush=True)
        finally: subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
    mcp.stop(); print(f"SUM sites {WHO} {NAME}: {dict(all_)}")
    for k, v in sorted(by.items()): print(f"     {v:4}x {k}")
{"typing": typing, "nav": nav, "sites": sites}[PART]()
