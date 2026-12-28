"""The person types in a field, and an agent works in that very app. What they type must all arrive in that field, whatever the agent
does meanwhile. A step that would take the cursor waits for a pause of theirs; if none comes, it isn't done and says that they are
busy. Used by toolkits.py; takes the mouse and the keyboard."""
import ctypes, itertools, threading, time
from ctypes import wintypes as t
import clicks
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
def comes(app, agent):
    """The person has the app in front, and the cursor in its first field."""
    h, _, (left, top, right, bottom) = window(app); u.SetWindowPos(t.HWND(h), None, 0, 0, 0, 0, 0x13); clicks.click(right - 40, bottom - 40); time.sleep(1.2)
    said = agent.act(app, ("click", "Full name")); time.sleep(.2); p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(u.GetForegroundWindow()), ctypes.byref(p)); return said[0] and p.value == int(app.id), said
def typing_in_the_same_app(app, agent):
    menu = [("click", "Actions"), ("click", "Refresh")] if app.name == "web" else [("menu", "Actions > Refresh")]
    steps = {"a text": [("type", "Email", "ada@example.com")], "a list": [("choose", "Plan", "Enterprise")], "a checkbox": [("click", "Newsletter")], "a row": [("click", "Parcel 1003")],
             "a button": [("click", "Save")], "a menu": menu, "a key": [("press", "tab")]}
    wrong = []
    for name, do in steps.items():
        ready, said = comes(app, agent)
        if not ready: wrong.append(f"{name}: the app wasn't in front with the cursor in its field: {said}"); continue
        before = settle(app); person = Typing(); time.sleep(.5); began = time.perf_counter(); ok, out = agent.act(app, *do); ms = round((time.perf_counter() - began) * 1000)
        time.sleep(.4); typed = person.stop(); got = settle(app); arrived = got[len(before):] if got.startswith(before) else f"({before}) {got}"; busy = BUSY in out
        print(f"       {name}: {'done' if ok else 'busy' if busy else 'FAILED'} in {ms} ms, {len(typed)} typed, {len(arrived)} arrived, {round(person.longest * 1000)} ms between two at most", flush=True)
        if arrived != typed: wrong.append(f"{name}: typed {typed}, arrived {arrived}; Email holds {holds(app, 'Email')!r}; {out.splitlines()[:3]}")
        if not ok and not busy: wrong.append(f"{name}: {out[:300]}")
    return not wrong, "\n       ".join(wrong)
def keys_go_where_the_cursor_is_after_the_pause(app, agent):
    """The person goes to another field while a key of the agent's waits. It is judged, and pressed, by where the cursor is then."""
    ready, said = comes(app, agent)
    if not ready: return False, said
    person, heard = Typing(), []; time.sleep(.5); acting = threading.Thread(target=lambda: heard.append(agent.act(app, ("press", "backspace")))); acting.start(); time.sleep(1); name = person.stop()
    key(9); time.sleep(.1); person = Typing(); time.sleep(.6); email = person.stop(); acting.join(); got = settle(app), settle(app, "Email")
    return heard[0][0] and got == (name, email[:-1]), (name, email, got, heard)
