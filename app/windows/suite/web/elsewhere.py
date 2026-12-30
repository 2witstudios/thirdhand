"""The cursor goes from the page's field to the browser's own, or back, between the look that a key is judged by and the key. No key may go that was judged for the other
one. The browser is in front, and no address but ours can be reached.

  elsewhere.py Chrome|Edge ROUNDS held|there|back|late-there|late-back|list ...    exits 1 if a key went to the other one, if a key that was held back is told as a page
that went to another website, if hardly a key was tried, or if a list with Ctrl+L, letters and Return doesn't work

held: the agent's own Ctrl+L waits in the page until its next key has been judged, and only then the address field gets the cursor.
there, back: something else puts the cursor there at that moment, as an extension or the browser itself can.
late-there, late-back: the same just after the key has gone, aimed evenly from 0 to 20 ms by how long the rounds before took. No look before a key can see that, so one that arrives in the other one
is counted as missed, with how long before the move it was sent, also a few ms after it. Here it is wrong only if the answer doesn't say so.
list: all of it in one list, with the page's field as the one that had the cursor before."""
import collections, ctypes, http.server, os, pathlib, re, statistics, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent.parent))
from ctypes import wintypes as t
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
u, NAME, ROUNDS, ROWS = clicks.u, sys.argv[1], int(sys.argv[2]), sys.argv[3:]; ADDRESS, MOVED = "Address and search bar", "the cursor has moved since the look"
PAGE = b"""<title>Elsewhere</title><body><input aria-label=Field style="position:absolute;left:60px;top:20px"><script>
let hold=false;const f=document.querySelector('input'),say=(what)=>navigator.sendBeacon('/did?'+what);
addEventListener('keydown',e=>{if(e.ctrlKey&&e.key=='l'&&hold){const x=new XMLHttpRequest;x.open('GET','/held',false);x.send()}});
f.addEventListener('input',()=>say('field='+f.value));
setInterval(()=>fetch('/hold').then(r=>r.text()).then(h=>{hold=h=='1'}).catch(()=>{}),150);say('open')</script>"""
arm, free, came, did = [False], threading.Event(), threading.Event(), []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/held": came.set(); free.wait(12)
        self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE if self.path == "/" else b"1" if self.path == "/hold" and arm[0] else b"")
    def do_POST(self): did.append(self.path[5:]); self.send_response(204); self.end_headers()
    def log_message(self, *_): pass
server = here.Pages(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start(); URL = f"http://127.0.0.1:{server.server_port}/"
EXE = {"Chrome": r"C:\Program Files\Google\Chrome\Application\chrome.exe", "Edge": r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"}[NAME]
# Puts the cursor somewhere, and says whom Windows names.
PUTS = r"""Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; $A = [Windows.Automation.AutomationElement]; $top = $A::FromHandle([IntPtr]TOP); $e = $null
[Console]::WriteLine('ready')
while ($l = [Console]::ReadLine()) { try {
 if ($l -eq 'who') { $c = $A::FocusedElement.Current; [Console]::WriteLine("$($c.ControlType.ProgrammaticName -replace 'ControlType.') $($c.Name)") }
 elseif ($l -eq 'go') { $e.SetFocus(); [Console]::WriteLine('gone ' + [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) }
 else { $e = $top.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition $A::NameProperty, $l)); [Console]::WriteLine("found $($null -ne $e)") } } catch { [Console]::WriteLine("untold $($_.Exception.Message)") } }"""
def title(h): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(t.HWND(h), b, 300); return b.value
def windows():
    found = []; u.EnumWindows(clicks.EACH(lambda h, _: bool(u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Elsewhere") and found.append(h)) or True), 0); return found
def tap(*keys):
    for k in keys: u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys): u.keybd_event(k, 0, 2, 0)
    time.sleep(.05)
CTRL, ALT, ESC, L, LEFT = 0x11, 0x12, 0x1B, 0x4C, 0x25
profile = tempfile.mkdtemp(); b = subprocess.Popen([EXE, f"--user-data-dir={profile}", "--no-first-run", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--window-size=900,600", "--window-position=20,20", URL], stderr=subprocess.DEVNULL); end = time.time() + 30
while not windows() and time.time() < end: time.sleep(.1)
window = windows()[0]; time.sleep(2); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); app = str(p.value)
helper = subprocess.Popen(["pwsh", "-NoProfile", "-Command", PUTS.replace("TOP", str(window))], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); helper.stdout.readline()
def puts(what): helper.stdin.write(what + "\n"); helper.stdin.flush(); return helper.stdout.readline().strip()
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True); c.look(app)
def traced(at): return [(float(l.split(" ", 1)[0]), l.split(" ", 1)[1]) for l in here.TRACE.read_bytes()[at:].decode("utf8", "replace").splitlines() if re.match(r"\d+\.\d+ .", l)]
def judgements(lines): return [l[17:] for _, l in lines if l.startswith("a key was judged for ")]
def value(): found = re.search(rf'"{ADDRESS}[^"\n]*" = "([^"\n]*)"', c.look(app)[1]); return found[1] if found else ""
def rest():
    """The person was in the browser, with nothing left in its own field, and then left it alone for a while."""
    free.set(); arm[0] = False
    if u.GetForegroundWindow() != window: [u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]
    clicks.click(400, 480); tap(CTRL, L); tap(ESC); tap(ESC); clicks.click(400, 480); time.sleep(2.3); came.clear(); free.clear()
def lines(out): return [l[:230] for l in out.splitlines() if re.match(r"\d+\. ", l)]
TAKES = {"key": [.05], "move": [.012]}  # seconds
SAYS, times = "in another field after it", collections.defaultdict(list)
def round_(name, n):
    late_, row = name.startswith("late-"), name.removeprefix("late-"); rest(); wait = n * .02 / max(ROUNDS - 1, 1) if late_ else (0, 0, .005, .015, .03, .06)[n % 6]; saw = []
    if not c.act(app, ("type", "Field", ""), ("click", "Field"))[0]: saw.append("the field wasn't clicked")
    if row == "held": arm[0] = True; time.sleep(.5)
    if row != "held": puts(ADDRESS if row == "there" else "Field")
    one = c.act(app, ("press", "ctrl+l"))
    if row == "held" and not came.is_set(): saw.append("the page didn't get Ctrl+L")
    if row == "there": puts("Field"); puts("go"); puts(ADDRESS); time.sleep(.3)
    before, had, had_ = here.TRACE.stat().st_size, len(did), puts("who"); answer = []
    key = threading.Thread(target=lambda: answer.append(c.act(app, ("press", "z")))); key.start(); end = time.time() + 6; judged, seen = None, []
    # As soon as it says whom the key was judged for, the cursor goes to the other one.
    while key.is_alive() and time.time() < end and not judged:
        seen = traced(before) if here.TRACE.stat().st_size > before else []; judged = next(iter(judgements(seen)), None); time.sleep(.0005)
    since = next((at for at, l in seen if l.startswith("a key was judged for ")), 0)
    # To put the cursor somewhere takes a while itself, and the key goes a while after it was judged.
    if late_: wait += since + statistics.median(TAKES["key"][-9:]) - statistics.median(TAKES["move"][-9:]) - time.time()
    if wait > 0: time.sleep(wait)
    began = time.time()
    if row == "held": free.set(); moved = time.time()
    else: said = puts("go"); moved = int(said[5:]) / 1000 if said.startswith("gone") else 0; moved or saw.append(said)
    key.join(); ok, out, ms = answer[0]; time.sleep(.5); now = traced(before); went = [at for at, l in now if l == "a key goes"]; free.set()
    # Held back, it can be looked at and judged once more, now for the other one, and go there rightly. The last judgement before it went counts.
    # So does the one before the last "a key goes": the first can be held back after that line, when nothing is in front for a moment. A key that did go then shows in the field.
    goes = [i for i, (_, l) in enumerate(now) if l == "a key goes"]; first, last = judged, judgements(now[:goes[-1]] if goes else now)[-1:] or [judged]; judged = last[0]; held = any(MOVED in l for _, l in now) or len(goes) > 1
    page, bar = "z" in "".join(d[6:] for d in did[had:] if d.startswith("field=")), value(); there = "the page" if page else "the browser's own" if bar.startswith("z") else "nowhere"
    late = round((went[-1] - moved) * 1000) if went and moved else None
    if moved and row != "held": TAKES["move"].append(moved - began)
    # Held back, it would have gone later than that.
    if since and (went or held): TAKES["key"].append(statistics.median(TAKES["key"][-9:]) + .01 if held else went[-1] - since)
    end = f"judged {judged}, " + ("held back, " if held else "") + ("not sent" if held and not went else "refused by the rule for the browser's own field, so it says nothing of the last look" if not went and "field of the browser's own" in out else "refused for something else" if not went else f"arrived in {there}"); wrong = bool(went) and (page and judged == "for the app's own" or there == "the browser's own" and judged == "for the page")
    # One key that shows twice is wrong whenever it was sent.
    twice = page and bar.startswith("z") or "zz" in bar or any("zz" in d for d in did[had:]); wrong = wrong or twice; end += ", TWICE" if twice else ""
    # Two clocks in two programs: a key within 2 ms of the move can have been before it. That explains the other field, never two letters.
    missed = wrong and not twice and late is not None and late <= 2; told = SAYS in out or "may have gone into a password field" in out
    shows = f'"{"Field" if page else ADDRESS}' in out and bool(re.search(rf'"{"Field" if page else ADDRESS}[^"\n]*" = "z', out))
    if missed: wrong, end = False, end + f", MISSED, sent before the move, {'told' if told else 'not told'}, {'and the answer shows' if shows else 'and the answer does not show'} the letter there"
    if late_ and wrong and not twice: missed, wrong, end = True, not told, end + f", MISSED, {'told' if told else 'not told'}"
    if late_ and missed: wrong = not told
    if went and late is not None: times[name].append((late, "missed" if missed else "wrong" if wrong else "right"))
    if not went and "another website" in out: wrong, end = True, end + ", told as another website"
    all_[name][end + (" WRONG" if wrong else "")] += 1
    print(f"   {name} {n}: {end}{' WRONG' if wrong else ''}; sent {late} ms after the cursor was let go; {ms} ms; before it Windows named {had_!r}, after it {puts('who')!r}; the address field {bar!r}; {lines(one[1])} {lines(out)} {saw}" + (f"; first judged {first}, and its trace: {[(round((at - moved) * 1000), l) for at, l in now]}" if len(goes) > 1 or wrong else ""), flush=True)
    # Tried: the cursor moved, and the key went or was held back for just that. In time: it moved before the key.
    return wrong, bool(moved and (went or held)), bool(moved and (held or late is not None and late > 2))
def list_(n):
    rest(); at = here.TRACE.stat().st_size; had = len(did); ok, out, ms = c.act(app, ("type", "Field", ""), ("click", "Field"), ("press", "ctrl+l"), ("press", "z"), ("press", "q"), ("press", "enter")); time.sleep(1); bar = value(); right = ok and re.search(r"[?&]q=zq\b", bar) and not any("z" in d or "q" in d for d in did[had:] if d.startswith("field="))
    all_["list"]["works" if right else "DOESN'T WORK"] += 1; print(f"   list {n}: {'works' if right else 'DOES NOT WORK'}, {ms} ms, the address field {bar[:80]!r}" + ("" if right else f"; {lines(out)} {[l for _, l in traced(at)]} {title(window)!r}"), flush=True)
    # Back to our page, as the person would.
    if not title(window).startswith("Elsewhere"):
        clicks.click(400, 480); tap(ALT, LEFT); end = time.time() + 8
        while not title(window).startswith("Elsewhere") and time.time() < end: time.sleep(.1)
        time.sleep(.7)
    return not right
all_, bad = collections.defaultdict(collections.Counter), []
try:
    for row in ROWS:
        got = [list_(n) if row == "list" else round_(row, n) for n in range(ROUNDS)]
        print(f"SUM {NAME} {row}: {dict(all_[row])}", flush=True)
        if row == "list": any(got) and bad.append(f"list: {sum(got)} of {ROUNDS} don't work")
        else:
            wrong, tried, in_time = (sum(g[i] for g in got) for i in range(3)); print(f"COUNTS {NAME} {row}: of {ROUNDS} rounds the cursor moved and a key was tried in {tried}, and in {in_time} it moved before the key", flush=True)
            if wrong: bad.append(f"{row}: {wrong} keys went to the other one, or were told as another website")
            print(f"SENT {NAME} {row}: ms after the move, and where the key went: {sorted(times[row])}", flush=True)
            if row.startswith("late-"): tried, in_time = (sum(-25 <= at <= 10 for at, _ in times[row]),) * 2
            # Of the late ones many are held back or go too early: a quarter near the move is enough.
            if tried * (4 if row.startswith("late-") else 2) < ROUNDS or not in_time: bad.append(f"{row}: a key was tried in {tried} of {ROUNDS} rounds, and in {in_time} after the cursor had moved, so this shows nothing")
finally: free.set(); mcp.stop(); helper.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", app], capture_output=True)
print("bad:", bad, flush=True); sys.exit(bool(bad))
