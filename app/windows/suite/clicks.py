"""Lists and menus lie over the person's window for some milliseconds. A click of theirs in just that time must reach
their window and choose nothing in the agent's app, and so must one on a menu's shadow. A window of the person's covers the app, and
is clicked as soon as something of the app's lies over it. Used by toolkits.py; takes the mouse."""
import ctypes, json, pathlib, subprocess, sys, threading, time, winreg
from ctypes import wintypes as t
u, dwm = ctypes.WinDLL("user32"), ctypes.WinDLL("dwmapi")
for f in ("GetForegroundWindow", "WindowFromPoint", "GetAncestor"): getattr(u, f).restype = t.HWND
u.WindowFromPoint.argtypes = [t.POINT]; u.GetAncestor.argtypes = [t.HWND, t.UINT]; EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
for f in ("IsWindowVisible", "GetWindowThreadProcessId", "GetWindowRect", "GetClassNameW", "SetWindowPos"): getattr(u, f).argtypes = None
def over(mine, pid):
    """The app's windows above this one: (window, class, place)."""
    found, r, p, c, name = [], t.RECT(), t.DWORD(), t.DWORD(), ctypes.create_unicode_buffer(80)
    @EACH
    def each(h, _):
        if h == mine: return False
        h = t.HWND(h); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value != pid or not u.IsWindowVisible(h): return True
        dwm.DwmGetWindowAttribute(h, 14, ctypes.byref(c), 4); u.GetWindowRect(h, ctypes.byref(r)); u.GetClassNameW(h, name, 80)
        if not c.value and r.right - r.left > 2 and r.bottom - r.top > 2: found.append((h.value, name.value, (r.left, r.top, r.right, r.bottom)))
        return True
    u.EnumWindows(each, 0); return found
MARK = 77  # by this the person's window tells these clicks from those that thirdhand sent again
def at(x, y): return u.GetAncestor(u.WindowFromPoint(t.POINT(x, y)), 2)
def click(x, y):
    """Gives the window that lay there as the button went down. A person holds it for some 50 ms."""
    u.SetCursorPos(x, y); there = at(x, y); u.mouse_event(2, 0, 0, 0, MARK); time.sleep(.05); u.mouse_event(4, 0, 0, 0, MARK); return there
def click_on(pid, x, y):
    """A click on a spot of Chrome's window, whatever lies over it. The window has the front only by the click."""
    found = []; name = ctypes.create_unicode_buffer(80)
    def each(h, _):
        p, r = t.DWORD(), t.RECT(); u.GetClassNameW(t.HWND(h), name, 80); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); u.GetWindowRect(t.HWND(h), ctypes.byref(r))
        if p.value == pid and name.value == "Chrome_WidgetWin_1" and u.IsWindowVisible(t.HWND(h)) and r.left <= x < r.right and r.top <= y < r.bottom and r.right - r.left >= 500: found.append(h)
        return True
    u.EnumWindows(EACH(each), 0)
    for h in found[:1]: u.SetWindowPos(t.HWND(h), t.HWND(-1), 0, 0, 0, 0, 0x13); click(x, y); u.SetWindowPos(t.HWND(h), t.HWND(-2), 0, 0, 0, 0, 0x13)
def bring(pid):
    """Brings Chrome to the front as the person does it: a click where it shows nothing, or on its title if a window lies over that. Says
    whether it came. The machine's own terminal can lie over most of the title, and a click there was one on the terminal."""
    found = []
    def each(h, _):
        name = ctypes.create_unicode_buffer(80); u.GetClassNameW(t.HWND(h), name, 80); p, r = t.DWORD(), t.RECT(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); u.GetWindowRect(t.HWND(h), ctypes.byref(r))
        # Its bubbles are windows of the same kind.
        if p.value != pid or name.value != "Chrome_WidgetWin_1" or not u.IsWindowVisible(t.HWND(h)) or r.right - r.left < 500: return True
        found.append(h); u.SetWindowPos(t.HWND(h), None, 0, 0, 0, 0, 0x13); time.sleep(.1)
        shows = [spot for spot in [(r.right - 40, r.bottom - 40), (r.right - 250, r.top + 20), *((x, r.top + 8) for x in range(r.right - 250, r.left + 200, -40))] if at(*spot) == h]
        if shows: click(*shows[0])
        return False
    u.EnumWindows(EACH(each), 0); end = time.time() + 1
    while found and u.GetForegroundWindow() != found[0] and time.time() < end: time.sleep(.01)
    return bool(found) and u.GetForegroundWindow() == found[0]
class Beside:
    """Another window of the test's own Chrome, in which the person clicks every half a second."""
    def __init__(self, web, page="about:blank"): self.web, self.page, self.clicks, self.away, self.on = web, page, 0, [], True
    def windows(self):
        found = []; name = ctypes.create_unicode_buffer(80); p = t.DWORD()
        def each(h, _):
            u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); u.GetClassNameW(t.HWND(h), name, 80)
            if p.value == self.web.pid and name.value == "Chrome_WidgetWin_1" and u.IsWindowVisible(t.HWND(h)): found.append(h)
            return True
        u.EnumWindows(EACH(each), 0); return found
    def __enter__(self):
        import here
        before = self.windows(); subprocess.run([here.ours[self.web.profile].args[0], f"--user-data-dir={self.web.profile}", "--new-window", self.page], timeout=20); end = time.time() + 10
        while not (new := [h for h in self.windows() if h not in before]) and time.time() < end: time.sleep(.05)
        self.window = new[0]; time.sleep(1); u.SetWindowPos(t.HWND(self.window), t.HWND(-1), 300, 200, 600, 450, 0x40); time.sleep(.3)
        self.thread = threading.Thread(target=self.go, daemon=True); self.eyes = threading.Thread(target=self.watch, daemon=True); self.thread.start(); time.sleep(1.2); self.eyes.start(); return self
    def go(self):
        while self.on: click(600, 520); self.clicks += 1; time.sleep(.45)
    def watch(self):
        """Whichever other window had the front, after how many clicks, and for how long. None is Windows' own moment between two."""
        name, last, since = ctypes.create_unicode_buffer(80), self.window, 0
        while self.on:
            now = u.GetForegroundWindow() or last
            if now != last:
                if last != self.window: u.GetClassNameW(t.HWND(last), name, 80); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(last), ctypes.byref(p)); self.away.append((self.clicks, "the agent's window" if p.value == self.web.pid else name.value, round((time.time() - since) * 1000)))
                last, since = now, time.time()
            time.sleep(.001)
    def stayed(self): return self.clicks > 0 and not self.away
    def __exit__(self, *_): self.on = False; self.thread.join(); u.PostMessageW(t.HWND(self.window), 0x10, None, None); time.sleep(1)
class Types(Beside):
    """They click there once, and then press these keys in turn, five a second."""
    def __init__(self, web, *keys): super().__init__(web); self.keys = keys
    def go(self):
        click(600, 520); time.sleep(.5)
        while self.on: k = self.keys[self.clicks % len(self.keys)]; u.keybd_event(k, 0, 0, 0); u.keybd_event(k, 0, 2, 0); self.clicks += 1; time.sleep(.2)
class Person:
    def __init__(self):
        self.said = []; self.p = subprocess.Popen([sys.executable, str(pathlib.Path(__file__).parent / "person.py")], stdout=subprocess.PIPE, text=True)
        self.window = json.loads(self.p.stdout.readline())["value"]; threading.Thread(target=lambda: [self.said.append(json.loads(l)) for l in self.p.stdout], daemon=True).start()
    def got(self, since): return [s["value"] for s in list(self.said) if s["what"] == "click" and s["at"] >= since]
    def front(self):
        """To the top, with a click where nothing of the app's lies."""
        for _ in range(3):  # a hosted machine's own programs come forward now and then
            u.SetWindowPos(t.HWND(self.window), None, 0, 0, 0, 0, 0x13); click(985, 685); time.sleep(.2)
            if u.GetForegroundWindow() == self.window: return True
        return False
def during(person, app, wanted, spot, do, how=click):
    """Clicks at `spot(place)` of the first window for which `wanted(class)`, while `do` goes on. Gives what `do` gave, and the click: what lay there, and whether the person got it."""
    going, hit, pid = True, {}, int(app.id)
    def watch():
        while going and not hit:
            for h, name, place in over(person.window, pid):
                if wanted(name):
                    x, y = spot(place, [p for w, _, p in over(person.window, pid) if w != h]); since = time.time(); hit.update(window=h, kind=name[:30], place=place, spot=(x, y), since=since, on=how(x, y)); time.sleep(.02); hit["after"] = at(x, y); break
    eyes = threading.Thread(target=watch); eyes.start()
    try: said = do(); time.sleep(.3)
    finally: going = False; eyes.join()
    if hit: hit["theirs"] = any(abs(a - hit["spot"][0]) < 3 and abs(b - hit["spot"][1]) < 3 for a, b in person.got(hit["since"])); hit["app"] = hit["on"] == hit["window"]
    # Another program's window came up there: that says nothing about the app's.
    p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(hit.get("after") or 0), ctypes.byref(p))
    if hit and not hit["theirs"] and hit["after"] != person.window and p.value != pid: print("       not counted, another window lay there:", hit, flush=True); hit = {}
    return said, hit
def values(app): return [r["value"] for r in app.rows() if r["what"] == "changed" and r.get("control") == "Plan"]
def a_click_just_then_chooses_nothing(app, agent):
    """The click is aimed at an option nobody asked for. Whatever becomes of the list, the answer must be true."""
    person, wrong, lost, seen = Person(), [], [], []; time.sleep(.5)
    try:
        for n in range(12):
            if not person.front(): seen.append("not in front"); continue
            plan, before = ("Team", "Enterprise")[n % 2], len(values(app))
            (ok, out), hit = during(person, app, lambda k: k != "SysShadow", lambda p, _: ((p[0] + p[2]) // 2, p[1] + 12), lambda: agent.act(app, ("choose", "Plan", plan)))
            chosen, line = values(app)[before:], (out.splitlines() + ["", ""])[1]; shows = f'"Plan" = "{plan}"' in agent.look(app)[1]
            seen.append((hit.get("app"), hit.get("theirs"))) if hit else seen.append("nothing over")
            if hit and not hit["theirs"]: lost.append(hit)
            if any(v != plan for v in chosen) or ok and not shows: wrong.append(f"asked for {plan}, the app was told {chosen}, shows it: {shows}; {line}; {hit}")
        for n in range(12):
            if not person.front(): seen.append("not in front"); continue
            before = sum(r["what"] == "menu" for r in app.rows())
            (ok, out), hit = during(person, app, lambda k: k != "SysShadow", lambda p, _: ((p[0] + p[2]) // 2, (p[1] + p[3]) // 2), lambda: agent.act(app, *([("click", "Actions"), ("click", "Refresh")] if app.name == "web" else [("menu", "Actions > Refresh")])))
            times = sum(r["what"] == "menu" for r in app.rows()) - before; seen.append(("menu", hit.get("app"), hit.get("theirs"))) if hit else seen.append("nothing over")
            if hit and not hit["theirs"]: lost.append(hit)
            if times > 1: wrong.append(f"the menu's command ran {times} times; {hit}")
    finally: person.p.terminate()
    print("       clicked (on the app's window, theirs):", {str(s): seen.count(s) for s in seen}, flush=True); return told(app, lost, wrong)
def told(app, lost, wrong):
    """A wrong command is always a failure. A lost click is named, and more than two of them are a failure too."""
    print(f"       clicked: {len(lost)} lost, {len(wrong)} wrong", *lost, sep="\n       lost: ", flush=True)
    time.sleep(.3); app.began = time.time(); return not wrong and len(lost) < 3, "\n       ".join(wrong) or lost
def server(): return "Server" in winreg.QueryValueEx(winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), "InstallationType")[0]
def a_menus_shadow_lets_clicks_through(app, agent):
    if app.name != "winforms": return True, ""
    was = t.BOOL(); u.SystemParametersInfoW(0x1024, 0, ctypes.byref(was), 0); u.SystemParametersInfoW(0x1025, 0, ctypes.c_void_p(1), 0)
    person, hits = Person(), []; time.sleep(.5)
    def beside(p, others):
        """In the shadow, and in nothing else of the app's."""
        inside = lambda x, y: any(o[0] <= x < o[2] and o[1] <= y < o[3] for o in others)
        for x, y in ((p[2] - 2, (p[1] + p[3]) // 2), ((p[0] + p[2]) // 2, p[3] - 2)):
            if not inside(x, y): return x, y
        return p[2] - 1, p[3] - 1
    try:
        for n in range(20):
            if person.front(): _, hit = during(person, app, lambda k: k == "SysShadow", beside, lambda: agent.act(app, ("menu", "Actions > Refresh"))); hit and hits.append(hit)
    finally: person.p.terminate(); u.SystemParametersInfoW(0x1025, 0, ctypes.c_void_p(was.value), 0)
    lost = [h for h in hits if not h["theirs"]]; print(f"       {len(hits)} clicks on a shadow, {len(hits) - len(lost)} of them the person's; {hits[:1]}", flush=True)
    time.sleep(.3); app.began = time.time()
    # Servers draw none, asked to or not, so there is nothing to click. Elsewhere none means that nothing was tested.
    server() and not hits and print("       not tested here: this server shows no shadows", flush=True)
    return (bool(hits) or server()) and not lost, lost or "no shadow came"
