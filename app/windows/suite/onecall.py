"""Measures: the person types in the agent's window as a dialog of it opens, and types on while the agent works in the dialog. Each key is written down with
what had the focus as it went, and what arrived where.   typeson.py APP [ROUNDS]"""
import collections, ctypes, os, pathlib, sys, threading, time
import here, mcp
from order import switch_to, t, u
from typist import click, title, under
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
class Info(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), *[(n, t.HWND) for n in ("active", "focus", "capture", "menu", "moves", "caret")], ("at", t.RECT)]
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 8; MAIN = f"Proof {NAME}"
c = mcp.start(full=True); app = check.App(NAME); main = u.FindWindowW(None, MAIN); shell = u.FindWindowW("Shell_TrayWnd", None); seen = collections.Counter(); now = lambda: time.time() * 1000
def words(h):
    text, n = ctypes.create_unicode_buffer(200), ctypes.c_size_t(); u.SendMessageTimeoutW(t.HWND(h), 13, 200, text, 2, 40, ctypes.byref(n)); return text.value
def focus():
    """What the next key goes to: the window in front, and the control with the focus."""
    info = Info(size=ctypes.sizeof(Info)); front = u.GetForegroundWindow(); u.GetGUIThreadInfo(u.GetWindowThreadProcessId(t.HWND(front), None), ctypes.byref(info))
    if not info.focus: return title(), "nothing"
    u.GetAncestor.restype = ctypes.c_void_p; root, kind = u.GetAncestor(t.HWND(info.focus), 2), ctypes.create_unicode_buffer(99); u.GetClassNameW(t.HWND(info.focus), kind, 99)
    button = "BUTTON" in kind.value.upper(); on = root == main and "main" or words(root); return title(), f"{on}: " + (f"button {words(info.focus)}" if button else "field" if "EDIT" in kind.value.upper() else "the window itself" if root == info.focus else kind.value)
class Person(threading.Thread):
    def __init__(self, letters): super().__init__(daemon=True); self.letters, self.keys, self.on = letters, [], True; self.start()
    def run(self):
        while self.on:
            letter = self.letters[len(self.keys) % len(self.letters)]; key = ord(letter.upper()); self.keys.append((now(), letter, *focus()))
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0); time.sleep(.05)
def field_of(text):
    found = []
    @ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
    def each(h, _): words(h) == text and found.append(h); return True
    u.EnumChildWindows(t.HWND(main), each, 0); return found[0]
def their(rows, what, control): return next((r["value"] or "" for r in reversed(rows) if r["what"] == what and r["control"] == control), "")
OPEN, WRITE, USE = ("click", "Rename…"), lambda n: ("type", "New name", f"Uwe{n}"), ("click", "Use this name")
try:
    switch_to(shell); c.act(app.id, ("type", "Email", "here")); field = field_of("here")
    for n in range(ROUNDS):
        for who, letters in {"nobody": "", "letters and spaces": "ab cd efg "}.items():
            for how in ("the dialog is open, text and press in one call", "all three in one call", "the dialog is open, two calls"):
                switch_to(shell); u.SendMessageW(t.HWND(field), 12, 0, ""); u.SetWindowPos(t.HWND(main), None, 0, 0, 0, 0, 0x13); r = t.RECT(); u.GetWindowRect(t.HWND(field), ctypes.byref(r)); click((r.left + r.right) // 2, (r.top + r.bottom) // 2); time.sleep(.3)
                if u.GetForegroundWindow() != main: sys.exit(f"their window isn't in front, so this shows nothing: {title()!r}, and under the click {under((r.left + r.right) // 2, (r.top + r.bottom) // 2)}")
                before, person, outs = len(app.rows()), None, []
                if how.startswith("the dialog"): c.act(app.id, OPEN); time.sleep(.3)
                person = letters and Person(letters); time.sleep(.3); began = now()
                for do in {"all": [[OPEN, WRITE(n), USE]], "the": [[WRITE(n), USE]] if "one call" in how else [[WRITE(n)], [USE]]}[how[:3]]: outs.append(c.act(app.id, *do)[1])
                ended = now(); time.sleep(.3)
                if person: person.on = False; person.join(); time.sleep(.2)
                last, keys = title(), person.keys if person else []; after = c.look(app.id)[1]; rows = app.rows()[before:]; said = "\n".join(outs) + after.split("<window")[0]
                named = [r["value"] for r in rows if r["what"] == "renamed"]; within = [k for k in keys if began <= k[0] <= ended]; into = collections.Counter(k[3] for k in within)
                kind = "not renamed" if not named else "exactly the agent's text" if named == [f"Uwe{n}"] else "ANYTHING ELSE"
                told = "a key" if "A key of the person's" in said else "holds something else" if "holds something else" in said else "a step failed" if "FAILED" in said else "nothing of it"
                seen[who, how, kind, "told: " + told, "keys in the dialog" if any("Rename: field" == k[3] for k in within) else "no key in the dialog"] += 1
                print(f"--- {who}, {how}, {n}: renamed {named}; {kind}; told {told}; {len(keys)} keys, within the call {len(within)}: {dict(into)}; in front at the end {last!r}", flush=True)
                for out in outs: print("  | " + out[:900].replace("\n", " / "), flush=True)
                for _ in range(4):
                    if 'dialog "Rename"' not in after: break
                    switch_to(shell); c.act(app.id, ("click", "Cancel")); time.sleep(.3); after = c.look(app.id)[1]
finally: app.close(); mcp.stop()
print(f"\n### {NAME}")
for k, v in sorted(seen.items()): print("| " + " | ".join(k) + f" | {v} |")
