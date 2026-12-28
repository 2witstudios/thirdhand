"""The person types in one window of an app while an agent works in another window of that same app. All windows of an app share one keyboard focus, so
whatever gives it to the agent's window takes what the person types along: into the agent's form, and it is saved there. Not one key may go astray, and
each step is heard by the app or refused with the reason. The person has a window of another app too, under the agent's, and the order of the three stays
as it is: putting back only the window they are in would leave the agent's over the other. `PROOF` is a checkout with proof/apps built.

  same_app.py APP [ROUNDS]     win32, winforms, wpf or winui
"""
import collections, ctypes, json, os, pathlib, random, subprocess, sys, threading, time
from ctypes import wintypes as t
import here, mcp
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10
WHY, CAME = "the person is in another window of this app", ("the person came to another window of this app", "A key of the person's came while the app had the keyboard")
u = ctypes.WinDLL("user32"); u.FindWindowW.restype = u.GetForegroundWindow.restype = t.HWND; EACH = ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM); u.SetProcessDPIAware()
def title(): text = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(u.GetForegroundWindow()), text, 99); return text.value
def click(x, y): u.SetCursorPos(x, y); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)

class Person(threading.Thread):
    """Types letters, some eleven a second, and never a z: that is the agent's. Notes each window that was in front meanwhile."""
    def __init__(self): super().__init__(daemon=True); self.typed, self.on, self.front = "", True, collections.Counter(); self.start()
    def run(self):
        while self.on:
            letter = "abcdefghijklmnopqrstuvwxy"[len(self.typed) % 25]; key = ord(letter.upper()); self.typed += letter
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0)
            for _ in range(10): self.front[title()] += 1; time.sleep(.006)
    def stop(self): self.on = False; self.join(); time.sleep(.2); return self

c = mcp.start(full=True); app = check.App(NAME); ours, theirs, wrong, table = f"Proof {NAME}", "Theirs", [], collections.defaultdict(collections.Counter)
box = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW(None, theirs)), ctypes.byref(box)); field = box.left + 90, box.top + (box.bottom - box.top) // 2
def into_theirs():
    """In the field, wherever this toolkit draws it: the letters show whether it was met."""
    click(*field); time.sleep(.25)
def find_field():
    global field
    for y in range(box.top + 34, box.bottom - 8, 6):
        before = len(app.rows()); click(box.left + 60, y); time.sleep(.1); u.keybd_event(65, 0, 0, 0); u.keybd_event(65, 0, 2, 0); time.sleep(.15)
        if any(r["control"] == "Theirs" for r in app.rows()[before:]): field = box.left + 60, y; return
    sys.exit("the person's own field wasn't found: this shows nothing")
def shown(rows): return next((r["value"] for r in reversed(rows) if r["control"] == "Theirs"), "")
def arrived(before, after, typed):
    """Every letter once and in order, at the one place where their click had put the cursor, and all else as it was."""
    old, new = shown(before), shown(after); return any(new == old[:i] + typed + old[i:] for i in range(len(old) + 1))

other = subprocess.Popen([sys.executable, "-c", "import tkinter as k; w = k.Tk(); w.title('Else'); w.geometry('260x120+100+520'); w.mainloop()"])
end = time.time() + 20
while not (last := u.FindWindowW(None, "Else")) and time.time() < end: time.sleep(.1)
time.sleep(.5)
THREE = {u.FindWindowW(None, theirs): "theirs", u.FindWindowW(None, ours): "the agent's", last: "their other"}
if None in THREE or len(THREE) != 3: sys.exit(f"not every window is there: {THREE}")
def order():
    """The three from the top."""
    found = []
    @EACH
    def each(h, _): found.extend([THREE[h]] * (h in THREE)); return True
    u.EnumWindows(each, 0); return found
def lay():
    """Theirs, the agent's, their other: without giving any the front."""
    above = 0
    for h in THREE: u.SetWindowPos(t.HWND(h), t.HWND(above), 0, 0, 0, 0, 0x13); above = h
    time.sleep(.1)

ON = False
def steps(n):
    """Name, steps, what the app has to have heard exactly once, and whether the step can do without the focus and so has to be done."""
    # The engine takes a tick to be off after on. Here it is neither first, and the answer is then "It didn't change", which is wrong but nothing of the focus's.
    if NAME in ("win32", "winforms"): yield "three states", [("click", "Updates")], ("changed", "Updates", (n + 1) % 3), True
    global ON
    ON, plan = not ON, ("Team", "Enterprise", "Free")[n % 3]
    yield "type", [("type", "Full name", f"Ada {n}")], ("changed", "Full name", f"Ada {n}"), True
    yield "choose", [("choose", "Plan", plan)], ("changed", "Plan", plan), True
    yield "tick", [("click", "Newsletter")], ("changed", "Newsletter", ON), True
    yield "press", [("click", "Save")], ("saved", "Save", ...), True
    yield "menu", [("menu", "Actions > Refresh")], ("menu", "Actions > Refresh", ...), True
    yield "row", [("click", f"Parcel {1001 + n % 4}")], ("selected", "Parcels", f"Parcel {1001 + n % 4}"), False
    yield "cursor", [("click", "Email")], None, False
    yield "type, key", [("type", "Email", f"ada{n}@example.com"), ("press", "z")], None, False
    yield "key", [("press", "z")], None, False  # after a step of its own in the other window, and they are back in theirs: it must not go there

try:
    find_field(); zs = 0
    for n in range(ROUNDS):
        for name, do, want, must in steps(n):
            if name == "key": c.act(app.id, ("type", "Email", f"eve{n}@example.com"))
            into_theirs(); lay(); was = order(); past = app.rows(); before = len(past); person = Person(); time.sleep(.3); ok, out, ms = c.act(app.id, *do); time.sleep(.3); person.stop(); rows = app.rows()[before:]; now = order()
            heard = want and sum((r["what"], r["control"]) == want[:2] and want[2] in (..., r["value"]) for r in rows); whole = arrived(past, past + rows, person.typed); away = {w: k for w, k in person.front.items() if w != theirs}
            strays = max([str(r["value"]).count("z") for r in rows if r["control"] == "Theirs"], default=0) - zs; zs += strays
            how = "refused" if WHY in out else "failed" if "FAILED" in out else "confirmed" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent"
            table[name][how, {None: "–", 0: "NO", 1: "yes"}.get(heard, f"{heard} times"), "yes" if whole else "NO", "yes" if away else "no"] += 1
            if strays: table[name + ", and the agent's key went into THEIR window"]["", "", "", ""] += strays
            bad = [w for w, so in {f"{strays} of the agent's keys went into the person's window": strays, f"keys astray: typed {person.typed}, there is {[r for r in rows if r['what'] in ('changed', 'key')][-3:]}": not whole, f"another window in front: {away}": away, f"the windows lay as {was}, and now as {now}": now != was,
                "the windows weren't laid as wanted, so this shows nothing of their order": was != list(THREE.values()), "not refused with the reason, and it can't have been done": how == "failed" and not (name == "three states" and "It didn't change" in out),
                "refused, and it can do without the focus": must and how == "refused", f"the app heard it {heard} times": want and heard != (how != "refused")}.items() if so]
            if name == "type" and how != "refused" and "field was left" not in out: bad.append("the answer doesn't say that the app may still go by the old text")
            wrong += [f"{name}, round {n}: {w}: {out[:400]}" for w in bad]
    # They come there just as the agent works. Then a key can still go astray, and the answer has to say so.
    seed = random.randrange(1 << 30); when = random.Random(seed)
    for n in range(3 * ROUNDS):
        click(box.left + 60, box.bottom + 150); time.sleep(.3); away = title(); past = app.rows(); before = len(past); got = {}
        agent = threading.Thread(target=lambda: got.update(out=c.act(app.id, ("type", "Full name", f"Eve {n}"), ("click", "Email"))[1])); agent.start(); time.sleep(when.uniform(0, .5))
        click(*field); time.sleep(.05); person = Person(); agent.join(); time.sleep(.5); person.stop(); rows, out = app.rows()[before:], got["out"]; whole = arrived(past, past + rows, person.typed); told = any(w in out for w in CAME)
        table["they come"]["it says so" if told else "refused" if WHY in out else "done", "–", "yes" if whole else "NO", "yes" if set(person.front) - {theirs} else "no"] += 1
        if away == theirs: wrong.append(f"they come, try {n}: they were there already, so this shows nothing")
        if not whole and not told: wrong.append(f"they come, try {n} of seed {seed}: keys astray, and the answer doesn't say so: {person.typed}, {rows[-3:]}: {out[:400]}")
finally: other.kill(); app.close(); mcp.stop()
print(f"\n### {NAME}: the person types in another window of the same app\n\n| Step | The answer | The app heard it | Every key of theirs arrived | Another window was in front | Times |\n|---|---|---|---|---|---|")
for name, of in table.items():
    for seen, k in of.items(): print(f"| {name} | " + " | ".join(seen) + f" | {k} |")
print(*(f"FAIL {w}" for w in wrong[:25]), sep="\n"); print(f"{len(wrong)} wrong"); sys.exit(bool(wrong))
