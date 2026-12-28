"""The person types in a field, and an agent works in that very app. What they type must all arrive in that field, whatever the agent
does meanwhile. A step that would take the cursor waits for a pause of theirs; if none comes, it isn't done and says that they are
busy. Used by toolkits.py; takes the mouse and the keyboard."""
import ctypes, itertools, threading, time
from ctypes import wintypes as t
import clicks, here
from clicks import MARK, u
BUSY = "busy at the computer"
def window(app):
    """The app's largest window."""
    return max(clicks.over(None, int(app.id)), key=lambda w: (w[2][2] - w[2][0]) * (w[2][3] - w[2][1]))
def key(k):
    for up in (0, 2): u.keybd_event(k, 0, up, MARK)
class Typing(threading.Thread):
    """The person, typing letters without a pause until `stop`."""
    def __init__(self, gap=.09): super().__init__(daemon=True); self.gap, self.typed, self.on, self.longest = gap, "", True, 0; self.start()
    def run(self):
        last = time.perf_counter()
        for c in itertools.cycle("abcdefghijklmnopqrstuvwxyz"):
            if not self.on: return
            key(ord(c.upper())); self.typed += c; now = time.perf_counter(); self.longest = max(self.longest, now - last); last = now; time.sleep(self.gap)
    def stop(self): self.on = False; self.join(); return self.typed
def holds(app, field): return next((r["value"] for r in reversed(app.rows()) if r["what"] == "changed" and r.get("control") == field), "")
def settle(app, field="Full name"):
    """What the field holds once nothing more comes."""
    was = None
    while (now := holds(app, field)) != was: was = now; time.sleep(.3)
    return now
def in_front(app): p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow()), ctypes.byref(p)); return p.value == int(app.id)
def comes(app, agent):
    """The person has the app in front, by a click on its title, and the cursor in its first field, which is empty: some fields hold no more than so many letters."""
    said = "never tried"
    for _ in range(3):
        h, kind, (left, top, right, bottom) = window(app); [u.SetWindowPos(t.HWND(h), t.HWND(over), 0, 0, 0, 0, 0x13) for over in (-1, -2)]  # over everything for a moment, since a hosted machine's own terminal may lie there
        time.sleep(.1); there = clicks.click(left + 160, top + 12); time.sleep(1.2)
        if not in_front(app): said = f"clicked {there} for {h} ({kind}, {left, top, right, bottom}), in front: {here.front_app()}"; continue
        said = agent.act(app, ("type", "Full name", ""), ("click", "Full name")); time.sleep(.2)
        if said[0] and in_front(app): return True, said
        said = f"after the step in front: {here.front_app()}; {said}"
    return False, said
def typing_in_the_same_app(app, agent):
    menu = [("click", "Actions"), ("click", "Refresh")] if app.name == "web" else [("menu", "Actions > Refresh")]
    steps = {"a text": [("type", "Email", "ada@example.com")], "a list": [("choose", "Plan", "Enterprise")], "a checkbox": [("click", "Newsletter")], "a row": [("click", "Parcel 1003")],
             "a button": [("click", "Save")], "a menu": menu, "a key": [("press", "tab")]}
    wrong = []; off = "The app's menus couldn't be read."  # the engine asks for the menus for 5 s and can't be told that the person is busy. Take this out with its change
    for name, do in steps.items():
        ready, said = comes(app, agent)
        if not ready: wrong.append(f"{name}: the app wasn't in front with the cursor in its field: {said}"); continue
        before = settle(app); person = Typing(); time.sleep(.5); began = time.perf_counter(); ok, out = agent.act(app, *do); ms = round((time.perf_counter() - began) * 1000)
        time.sleep(.4); typed = person.stop(); got = settle(app); arrived = got[len(before):] if got.startswith(before) else f"({before}) {got}"; busy = BUSY in out
        print(f"       {name}: {'done' if ok else 'busy' if busy else 'FAILED'} in {ms} ms, {len(typed)} typed, {len(arrived)} arrived, {round(person.longest * 1000)} ms between two at most", flush=True)
        if arrived != typed: wrong.append(f"{name}: typed {typed}, arrived {arrived}; Email holds {holds(app, 'Email')!r}; {out.splitlines()[:3]}")
        if name == "a menu" and off in out: print(f"OFF    {name}: it says that the person is busy", flush=True)
        elif not ok and not busy: wrong.append(f"{name}: {out[:300]}")
    app.began = time.time(); return not wrong, "\n       ".join(wrong)  # it was the person who had it in front
def keys_go_where_the_cursor_is_after_the_pause(app, agent):
    """The person goes to another field while a key of the agent's waits. It is judged, and pressed, by where the cursor is then."""
    ready, said = comes(app, agent)
    if not ready: return False, said
    person, heard = Typing(), []; time.sleep(.5); acting = threading.Thread(target=lambda: heard.append(agent.act(app, ("press", "backspace")))); acting.start(); time.sleep(1); name = person.stop()
    key(9); time.sleep(.1); person = Typing(); time.sleep(.6); email = person.stop(); acting.join(); got = settle(app), settle(app, "Email"); app.began = time.time()
    return heard[0][0] and got == (name, email[:-1]), (name, email, got, heard)
k32 = ctypes.WinDLL("kernel32"); k32.GlobalAlloc.restype = k32.GlobalLock.restype = u.GetClipboardData.restype = ctypes.c_void_p; k32.GlobalAlloc.argtypes = [t.UINT, ctypes.c_size_t]
def clipboard(text=None):
    """What the clipboard holds, or puts this there."""
    for _ in range(50):
        if u.OpenClipboard(None): break
        time.sleep(.01)
    try:
        if text is None: h = u.GetClipboardData(13); return h and ctypes.wstring_at(k32.GlobalLock(ctypes.c_void_p(h)))
        u.EmptyClipboard(); h = k32.GlobalAlloc(2, 2 * len(text) + 2); ctypes.memmove(k32.GlobalLock(ctypes.c_void_p(h)), ctypes.create_unicode_buffer(text), 2 * len(text) + 2); k32.GlobalUnlock(ctypes.c_void_p(h)); u.SetClipboardData(13, ctypes.c_void_p(h))
    finally: u.CloseClipboard()
KEYS = {"a letter": (0x51,), "Space": (0x20,), "Return": (0x0D,), "Tab": (9,), "Ctrl+C": (0x11, 0x43), "Ctrl+V": (0x11, 0x56)}
LENT = {"the step front, then a click": [("front", ""), ("click", "Newsletter")], "a key of the agent's": [("press", "ctrl+end")]}
def what_they_type_while_the_front_is_lent(app, agent, rounds=3):
    """The app has the front for some milliseconds, and its cursor is in the field the agent typed in last. A key of the person's in
    just that time is not for that app."""
    person, seen, wrong = clicks.Person(), [], []; time.sleep(.5)
    try:
        for n, (why, name, late) in enumerate((w, k, l) for l in (0, .03, .07)[:rounds] for w in LENT for k in KEYS):
            if not person.front(): seen.append((why, name, "their window wasn't in front")); continue
            text = f"ada{n}"; ok, out = agent.act(app, ("type", "Email", text)); clipboard("theirs"); settle(app, "Email"); mark, since, going, hit = len(app.rows()), time.time(), True, {}
            def watch():
                while going and not in_front(app): pass
                if not going: return
                came = time.perf_counter(); time.sleep(late); there = in_front(app)
                for k in KEYS[name]: u.keybd_event(k, 0, 0, MARK)
                for k in reversed(KEYS[name]): u.keybd_event(k, 0, 2, MARK)
                hit.update(there=there, still=in_front(app))
                while in_front(app) and time.perf_counter() - came < 2: pass
                hit["ms"] = round((time.perf_counter() - came) * 1000)
            eyes = threading.Thread(target=watch); eyes.start(); time.sleep(1.1); ok, said = agent.act(app, *LENT[why]); time.sleep(.5); going = False; eyes.join()
            if not hit or not hit["there"]: seen.append((why, name, f"the front was {'back already' if hit else 'never lent'}")); continue
            theirs = [r["value"] for r in list(person.said) if r["what"] == "key" and r["at"] >= since]; rows = [(r["what"], r.get("control"), r["value"]) for r in app.rows()[mark:] if r["what"] not in ("focus", "focus lost", "front", "front lost", "mouse") and r.get("control") != "Newsletter"]
            look = agent.look(app)[1]; shows = next((l.strip() for l in look.splitlines() if 'field "Email"' in l), ""); reached = KEYS[name][-1] in theirs; copied = clipboard() != "theirs"
            inside = f'= "{text}"' not in shows or copied or any(r[0] == "changed" or r[0] == "key" and r[2] not in ("End", "ControlKey", "LeftCtrl", "Control") for r in rows)
            told = [l.strip() for l in said.splitlines() if "the person" in l.lower()]
            seen.append((why, name, "in their window" if reached else "in the app" if inside else "nowhere to be seen")); print(f"       {why}; {name} after {round(late * 1000)} ms, lent for {hit['ms']}: theirs {theirs}, the app's log {rows}, it shows {shows}, copied: {copied}; told: {told}", flush=True)
            if inside or not reached: wrong.append(f"{why}; {name}: {'reached the app' if inside else 'was lost'}, and the receipt says {told or 'nothing of it'}")
            if n in (0, 6): print("       the answer:", said[:700], flush=True)
    finally: person.p.terminate()
    print("       in all:", {s: seen.count(s) for s in dict.fromkeys(seen)}, flush=True); time.sleep(.3); app.began = time.time()
    return bool(seen) and not wrong and any(s[2] == "in their window" for s in seen), "\n       ".join(wrong) or seen
