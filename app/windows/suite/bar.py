"""The person leaves the cursor in the browser's own field, with an address half typed. No key of an agent's may go there, unless the
agent itself put the cursor there. What the page and the field hold afterwards decides. Takes the mouse and the keyboard.
The browser stays in front for that, and so each key has to arrive. From behind these browsers lose nearly every one, so there none is sent, and
nothing is lent for it."""
import ctypes, http.server, os, pathlib, re, subprocess, sys, tempfile, threading, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks, here
from ctypes import wintypes as t
from mcp import start
u, bad, opened, asks, fields = clicks.u, [], [], "asks" in sys.argv, "fields" in sys.argv
PAGE = b"""<title>Keys1</title><body><input aria-label=Field value=words style="position:absolute;left:60px;top:20px"><button style="position:absolute;left:60px;top:60px" onclick="setTimeout(()=>{document.querySelector('input').value='said '+prompt('Whom')})">Ask</button><button style="position:absolute;left:160px;top:60px" onclick="this.dataset.n=1">Go</button>
<button style="position:absolute;left:260px;top:60px" onclick="setTimeout(()=>{if(confirm('Shut'))window.close()})">Shut</button><button style="position:absolute;left:360px;top:60px" onclick="setTimeout(()=>window.close())">End</button><button style="position:absolute;left:460px;top:60px" onclick="setTimeout(()=>{alert('Delete this')},5000)">Later</button><button style="position:absolute;left:460px;top:100px" onclick="window.open('/two?'+Date.now())">New</button>
<button style="position:absolute;left:60px;top:100px" onclick="setTimeout(()=>{if(confirm('Soon'))setTimeout(()=>window.close(),1000)})">Soon</button><button style="position:absolute;left:160px;top:100px" onclick="onbeforeunload=e=>{e.preventDefault();e.returnValue='x'}">Keep</button><input type=file aria-label=Pick style="position:absolute;left:260px;top:100px">
<script>let had=[];addEventListener('keydown',e=>{had.push(e.key);document.title='Keys1 '+had.length+' '+had.slice(-4).join(' ')})</script>"""
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self): opened.append(self.path); self.send_response(200); self.send_header("Content-Type", "text/html"); self.end_headers(); self.wfile.write(PAGE)
    def log_message(self, *_): pass
server = here.Pages(("127.0.0.1", 0), H); threading.Thread(target=server.serve_forever, daemon=True).start()
def title(h): b = ctypes.create_unicode_buffer(400); u.GetWindowTextW(t.HWND(h), b, 400); return b.value
def windows():
    found = []
    def each(h, _):
        if u.IsWindowVisible(t.HWND(h)) and title(h).startswith("Keys1"): found.append(h)
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def facts(pid):
    """The windows of the browser's that can be seen, and which of them can be used."""
    found, p = [], t.DWORD()
    def each(h, _):
        u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(t.HWND(h)):
            kind = ctypes.create_unicode_buffer(80); u.GetClassNameW(t.HWND(h), kind, 80)
            found.append(f"{h:x} {kind.value} {title(h)[:20]!r} owner {u.GetWindow(t.HWND(h), 4) or 0:x} usable {bool(u.IsWindowEnabled(t.HWND(h)))} front {u.GetForegroundWindow() == h}")
        return True
    u.EnumWindows(clicks.EACH(each), 0); return found
def tap(*keys):
    for k in keys: u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys): u.keybd_event(k, 0, 2, 0)
    time.sleep(.05)
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1800]}"), flush=True); ok or bad.append(name)
subprocess.run(["clip"], input=b"pasted", check=True)
CTRL, ESC, L, F = 0x11, 0x1B, 0x4C, 0x46
# No site but ours can be reached: a key gone astray could open one from the address bar.
# Over the window in front only a topmost one can be laid, so the browser's is that for a moment.
for name, exe in [b for b in (("Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe"), ("Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")) if b[0] in sys.argv or not {"Chrome", "Edge"} & set(sys.argv)]:
    profile = tempfile.mkdtemp(); b = subprocess.Popen([exe, f"--user-data-dir={profile}", "--no-first-run", "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1", "--window-size=700,480", "--window-position=20,20", f"http://127.0.0.1:{server.server_port}/"], stderr=subprocess.DEVNULL); end = time.time() + 20
    while not windows() and time.time() < end: time.sleep(.1)
    window = windows()[0]; time.sleep(1.5); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(window), ctypes.byref(p)); a = str(p.value); person = clicks.Person(); time.sleep(1)
    c = start(full=True); c.look(a)
    def holds(what):
        """The text of a field, as a look tells it."""
        found = re.search(rf'"{what}[^"\n]*" = "([^"\n]*)"', c.look(a)[1]); return found and found[1]
    def in_theirs(*keys):
        """The person in the browser, which stays in front: a click on the page where nothing is, and these keys."""
        [u.SetWindowPos(t.HWND(window), t.HWND(z), 0, 0, 0, 0, 0x13) for z in (-1, -2)]; clicks.click(400, 380); time.sleep(.2)
        for k in keys: tap(*k) if isinstance(k, tuple) else tap(k)
        time.sleep(.2); had = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow()), ctypes.byref(had)); return had.value == p.value  # a find bar can be a window of its own
    def rest(): in_theirs((CTRL, F), ESC, (CTRL, L), ESC, ESC); in_theirs()
    def others():
        """The browser's other windows, whatever page they show. Its bubbles have no title."""
        found, who = [], t.DWORD()
        def each(h, _):
            u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(who))
            if who.value == int(a) and h != window and u.IsWindowVisible(t.HWND(h)) and title(h): found.append(h)
            return True
        u.EnumWindows(clicks.EACH(each), 0); return found
    def lines(out): return [l for l in out.splitlines() if re.match(r"\d+\. ", l)]
    def seen(own): return holds(own), holds("Field"), title(window), len(opened)
    ADDRESS, FIND = "Address and search bar", "Find"
    WORDS = [0x5A, 0x51, 0x4A]  # z, q, j
    # The very first thing an agent does is a click on a button. The browser and its address bar were there before it came.
    for press in ("x", "enter"):
        c = start(full=True); rest(); on = in_theirs((CTRL, L), *WORDS); time.sleep(2.2); did = c.act(a, ("click", "Go"))[1]; was = seen(ADDRESS); ok, out, _ = c.act(a, ("press", press)); time.sleep(.3); now = seen(ADDRESS)
        check(f"{name}: after an agent's very first click, {press} doesn't go into the address bar", on and "zqj" in (was[0] or "") and not ok and now == was, (on, was, now, lines(did), lines(out)))
    # c) Nobody has used the field yet.
    in_theirs((CTRL, L), *WORDS); time.sleep(2.2); c.act(a, ("click", "Field")); was = seen(ADDRESS); ok, out, _ = c.act(a, ("press", "x")); time.sleep(.3); now = seen(ADDRESS)
    check(f"{name}: letters are in the address bar to begin with", was[0] and "zqj" in was[0], (was, c.look(a)[1]))
    check(f"{name}: no letter in the address bar, the field used by nobody before", now[0] == was[0] and now[3] == was[3], (was, now, out))
    # a) and b) A button or a text leaves the cursor in the browser's own field. A click or a text in the page's field takes it out, and then the key
    # goes there. But it never goes into theirs.
    # In Chrome what has the cursor changes with the front while the find bar is open, so there it can be refused for that.
    for own, where, key in () if asks else ((ADDRESS, "the address bar", L), (FIND, "the find bar", F)):
        for step in (("click", "Go"), ("type", "Field", "words"), ("click", "Field")):
            for press in ("x", "enter", "escape", "ctrl+v"):
                rest(); there = in_theirs((CTRL, key), *WORDS); time.sleep(2.2); clicked = c.act(a, step)[1]
                was = seen(own); ok, out, _ = c.act(a, ("press", press)); time.sleep(.3); now = seen(own); why = "field of the browser's own" in out
                if not there or not was[0] or "zqj" not in was[0]: check(f"{name}: their letters are in {where}", False, (there, was, clicked, c.look(a)[1])); continue
                # A known limit: Edge closes its find bar by itself when its page gets an Escape, and the word in it goes too.
                edges = (name, own, press, now[0]) == ("Edge", FIND, "escape", None)
                refused = not ok and (why or key == F) and now == was; went = ok and (now[0] == was[0] or edges) and now[3] == was[3] and now[2] != was[2]
                print(f"       {step[0]} {step[1]}, {press}, {where}: {'refused' if refused else 'into the page' if went else 'neither'}", flush=True)
                check(f"{name}: after {step[0]} {step[1]!r}, {press} doesn't go into {where}", refused or step[1] == "Field" and went, (was, now, lines(clicked), lines(out)))
    if fields: person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", a], capture_output=True); continue
    # d) What the agent itself brought about.
    rest(); time.sleep(2.2); c.act(a, ("click", "Field")); one = c.act(a, ("press", "ctrl+l")); time.sleep(.3); two = c.act(a, ("press", "x")); time.sleep(.3)
    check(f"{name}: letters go into the address bar after the agent's own Ctrl+L", two[0] and "x" in (holds(ADDRESS) or ""), (one, two, holds(ADDRESS)))
    # e) The same, but the person goes on there.
    rest(); time.sleep(2.2); c.act(a, ("click", "Field")); c.act(a, ("press", "ctrl+l")); in_theirs((CTRL, L), *WORDS); time.sleep(2.2); was = seen(ADDRESS); ok, out, _ = c.act(a, ("press", "x")); time.sleep(.3)
    check(f"{name}: not once the person has typed there since", not ok and seen(ADDRESS) == was, (was, seen(ADDRESS), out))
    # What the page asks: no key goes there, as nobody can say whose tab asks. Its field and its buttons work.
    rest(); time.sleep(2.2); one = c.act(a, ("click", "Ask")); time.sleep(.7); print("       " + "; ".join(facts(p.value)))
    for press in ("x", "enter", "escape"):
        ok, out, _ = c.act(a, ("press", press)); time.sleep(.3); there = c.look(a)[1]
        check(f"{name}: no {press} into what the page asks", not ok and "which of its tabs" in out and '"Whom"' in there and '= "x"' not in there, (lines(one[1]), lines(out), there))
    one, two = c.act(a, ("type", "Whom", "Ada")), c.act(a, ("click", "OK")); time.sleep(.7)
    check(f"{name}: its field and its OK work", holds("Field") == "said Ada", (lines(one[1]), lines(two[1]), c.look(a)[1]))
    c.act(a, ("click", "Ask")); time.sleep(.7); two = c.act(a, ("click", "Cancel")); time.sleep(.7)
    check(f"{name}: and its Cancel", holds("Field") == "said null", (lines(two[1]), c.look(a)[1]))
    c.act(a, ("click", "Field")); three = c.act(a, ("press", "x")); check(f"{name}: and then a key goes to the page again", three[0] and (holds("Field") or "").endswith("x"), (lines(three[1]), holds("Field")))
    rest(); time.sleep(2.2); c.act(a, ("click", "Field")); one = c.act(a, ("press", "ctrl+n")); time.sleep(1.5); two = c.act(a, ("press", "x")); time.sleep(.3); there = c.look(a)[1]
    # The person was in this browser since the agent came, so a window that is new can be theirs.
    came = 'window "new tab' in there.lower(); check(f"{name}: no letter goes into the agent's new window before it used something there", came and not two[0] and "isn't known to be in the window" in two[1], (lines(one[1]), lines(two[1]), there))
    own = re.search(r'window "New Tab.*?\[(e\d+)\] textfield "Address', there, re.S | re.I); three = c.act(a, ("click", own[1] if own else ADDRESS)); four = c.act(a, ("press", "x")); time.sleep(.3); there = c.look(a)[1]
    check(f"{name}: and then it does", four[0] and re.search(r'"Address[^"\n]*" = "x', there), (lines(three[1]), lines(four[1]), re.findall(r'.*"Address.*', there), there))
    # f) The person has one tab, with a letter half written or a question open, and the agent works in another above it, which its click closes.
    # A page can close only a tab that a page has opened, so theirs opens it: the last button there. In a button's `onclick` it has to
    # be `window.open`: `open` alone is the document's there, and empties the page.
    TAB, SPACE = 0x09, 0x20
    text = (TAB, *WORDS, *[TAB] * 6, SPACE); finds = "their find bar"; OWN = "the tab's own Close"; stays = "they change tabs after the answer"
    def tab_close(): found = re.search(r'tab "[^"\n]*" selected\n\s*\[(e\d+)\] button "Close', c.look(a)[1]); return found[1] if found else "no such button"
    for what, theirs, closes in (("their text", text, ("Shut", "OK")), ("closed a second after the answer", text, ("Soon", "OK")), ("closed by its own button, and the page asks", text, ("Keep", OWN, "Leave")),
            (finds, text, ("Shut", "OK")), (stays, text, ("Shut", "Cancel")), ("their question", (*[TAB] * 6, SPACE, TAB, SPACE), ("End",))):
        [u.PostMessageW(t.HWND(w), 0x10, 0, 0) for w in others()]; time.sleep(.7); rest(); in_theirs(*theirs)
        if what == finds: time.sleep(1.5); tap(CTRL, 0x31); time.sleep(.5); tap(CTRL, F); time.sleep(.3); [tap(k) for k in WORDS]; tap(CTRL, 0x32)
        time.sleep(3); in_theirs(); time.sleep(3.5); before = c.look(a)[1]; mine = re.search(r"/two\?\d+", before); did = []
        for button in closes: did += lines(c.act(a, ("click", tab_close() if button == OWN else button))[1]); time.sleep(1)
        if closes[0] == "Soon": time.sleep(1)
        if what == stays: tap(CTRL, 0x31); time.sleep(1)
        if what == finds: print("       " + "; ".join(facts(p.value)))
        was = c.look(a)[1]; found = holds(FIND); pressed = [c.act(a, ("press", press)) for press in ("enter", "escape", "x")]; time.sleep(.5); there = c.look(a)[1]
        asks = ["Delete this" in x for x in (was, there)]; field = [re.findall(r'"Field" = .*', x) for x in (was, there)]; print(f"       {what}: did {did}, their question {asks}, their field {field}, the keys {[lines(x[1]) for x in pressed]}", flush=True)
        # Without this the rest shows nothing.
        check(f"{name}: the agent's tab was up and isn't any more, {what}", bool(mine) and mine[0] not in was, (before, did, was))
        check(f"{name}: no key into the person's tab that came up, {what}", not any(x[0] for x in pressed) and asks[0] == asks[1] and field[0] == field[1], ([lines(x[1]) for x in pressed], before, was, there))
        if what == "their question": check(f"{name}: their question was open", asks[0], was)
        elif what != finds: check(f"{name}: their text was up, {what}", any("zqj" in f for f in field[0]), was)
        if what == finds: check(f"{name}: their find bar was up, and is as it was", found and "zqj" in found and holds(FIND) == found, (found, holds(FIND), was))
        if what == stays: in_theirs(); tap(CTRL, 0x32); time.sleep(.3); tap(CTRL, 0x57); time.sleep(.5)
    c.act(a, ("click", "OK")); time.sleep(.5)
    def ready(): [u.PostMessageW(t.HWND(w), 0x10, 0, 0) for w in others()]; time.sleep(.7); rest(); time.sleep(2.2); return lines(c.act(a, ("click", "Field"))[1])
    # The agent clicks, the person clicks in their own window, and what they click opens an address in this browser: a tab of theirs that
    # comes up after the agent's step. Nothing of theirs touched the browser, so only the tab tells.
    did = ready() + lines(c.act(a, ("click", "Go"))[1]); had = len(opened); person.front()
    subprocess.Popen([exe, f"--user-data-dir={profile}", f"http://127.0.0.1:{server.server_port}/two"], stderr=subprocess.DEVNULL); time.sleep(3)
    if u.GetForegroundWindow() != window:
        me, other = ctypes.windll.kernel32.GetCurrentThreadId(), u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow()), None)
        u.AttachThreadInput(me, other, True); u.SetForegroundWindow(t.HWND(window)); u.AttachThreadInput(me, other, False); time.sleep(.5)
    there = u.GetForegroundWindow() == window and len(opened) > had; was = seen(ADDRESS); pressed = [c.act(a, ("press", press)) for press in ("x", "enter", "escape")]; time.sleep(.3); now = seen(ADDRESS)
    print(f"       a link of theirs: did {did}, the keys {[lines(x[1]) for x in pressed]}", flush=True)
    check(f"{name}: their link opened a tab, and it is up", there and "/two" in (was[0] or ""), (there, was, facts(p.value)))
    check(f"{name}: no key into the tab that their link opened", not any(x[0] for x in pressed) and now == was, (was, now)); in_theirs(); tap(CTRL, 0x57); time.sleep(.7)
    # What belongs to the browser's window goes by the tab that is up in it. The agent's own bubble over its own tab takes a key.
    ready(); had = len(facts(p.value)); one = c.act(a, ("press", "ctrl+d")); time.sleep(1); came, there = facts(p.value), c.look(a)[1]
    name_of = re.search(r'\[(e\d+)\] textfield "(?:Bookmark name|Name|Favou?rite name)', there); two = c.act(a, ("click", name_of[1] if name_of else "no name")); three = c.act(a, ("press", "escape")); time.sleep(.7); left = len(facts(p.value))
    print(f"       the agent's bubble: {came}, {lines(one[1])}, {lines(two[1])}, {lines(three[1])}", flush=True)
    check(f"{name}: a key goes into the agent's bubble over its own tab", len(came) > had and three[0] and left < len(came), (had, came, left, there))
    # Whether the tabs are still told behind a file window is only said. Untold, the key is refused.
    ready(); pick = re.search(r'\[(e\d+)\] button "Pick', c.look(a)[1]); one = c.act(a, ("click", pick[1] if pick else "Pick")); came_by = time.time() + 15
    # It takes the front once it is there. The first one on a machine can take longer than 2.5 s, and if nobody ends it, it stands in the way of all that follows.
    while u.GetForegroundWindow() == window and time.time() < came_by: time.sleep(.05)
    time.sleep(1); print(f"       the file window took {time.time() - came_by + 14:.1f} s and has the front: {u.GetForegroundWindow() != window}, it is {here.front_app()}", flush=True)
    # Edge's isn't in the look at times, long after it has the front (4 of 47 logs). A key is refused then, which is only said here, so that it isn't
    # hidden by waiting. How long it takes to be told, and the browser's window to be on again, is printed, and each has an end that is red.
    is_told = lambda out: 'dialog "Open"' in out; began = time.time(); came, there = facts(p.value), c.look(a)[1]; at_once = is_told(there); tabs = len(re.findall(r'(?m)^\s*(?:\[e\d+\] )?tab "', there)); two = c.act(a, ("press", "escape"))
    print(f"       a file window: {came}, told at once {at_once}, tabs told {tabs}, {lines(one[1])}, {lines(two[1])}\n{there[:1500]}", flush=True)
    if not two[0]:
        print(f"       ESCAPE REFUSED, and the file window {'was told' if at_once else 'was NOT TOLD'}", flush=True)
        while not is_told(there) and time.time() < began + 20: there = c.look(a)[1]
        check(f"{name}: the file window is told", is_told(there), there); print(f"       told after {time.time() - began:.1f} s: Cancel: {lines(c.act(a, ('click', 'Cancel'))[1])}, in front {here.front_app()}", flush=True)
    ended = time.time()
    while not u.IsWindowEnabled(t.HWND(window)) and time.time() < ended + 15: time.sleep(.05)
    check(f"{name}: the file window is closed again, so the browser can be used", u.IsWindowEnabled(t.HWND(window)), facts(p.value)); print(f"       the browser's window is on after {time.time() - ended:.1f} s", flush=True); time.sleep(.7)
    # The person left the cursor on a button of the page and the agent clicks its field from behind. Back by Alt+Tab, their letter comes after what
    # is there, and replaces nothing.
    for n in range(3):
        [u.PostMessageW(t.HWND(w), 0x10, 0, 0) for w in others()]; time.sleep(.5); rest(); c.act(a, ("type", "Field", "words")); on = in_theirs(TAB, TAB, TAB); person.front(); time.sleep(2.3)
        did = lines(c.act(a, ("click", "Field"))[1]); time.sleep(.3); u.keybd_event(0x12, 0, 0, 0); tap(TAB); u.keybd_event(0x12, 0, 2, 0); time.sleep(.6); there = u.GetForegroundWindow() == window
        tap(0x4B); time.sleep(.3); check(f"{name}: the person's next letter replaces nothing, try {n}", on and there and holds("Field") == "wordsk", (on, there, holds("Field"), did))
    # g) From behind: no key at all, their app keeps the front all the while, and what works instead does.
    [u.PostMessageW(t.HWND(w), 0x10, 0, 0) for w in others()]; time.sleep(.7); rest(); person.front(); time.sleep(2.3); c.act(a, ("type", "Field", "words")); person.front(); away, on = [], [True]
    def watches():
        while on[0]: (h := u.GetForegroundWindow()) == person.window or away.append(h); time.sleep(.0005)
    eyes = threading.Thread(target=watches); eyes.start()
    for press in ("x", "enter", "escape", "down", "ctrl+v", "ctrl+t", "backspace"):
        time.sleep(.3); was = seen(ADDRESS), len(windows()); del away[:]; ok, out, ms = c.act(a, ("press", press)); time.sleep(.6); now = seen(ADDRESS), len(windows())
        check(f"{name}, from behind: no {press}, and the front stays theirs ({ms} ms)", not ok and "lose nearly every one" in out and now == was and not away, (was, now, away[:5], lines(out)))
    on[0] = False; eyes.join(); ok, out, _ = c.act(a, ("type", "Field", "again"), ("click", "Go")); check(f"{name}, from behind: a text and a click do go", holds("Field") == "again" and u.GetForegroundWindow() == person.window, out)
    person.p.kill(); subprocess.run(["taskkill", "/F", "/T", "/PID", a], capture_output=True)
print(f"{len(bad)} failed", flush=True); os._exit(bool(bad))  # its threads still print, which an ordinary end can trip over
