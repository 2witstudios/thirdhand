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
try:
    switch_to(shell); c.act(app.id, ("type", "Email", "here")); field = field_of("here")
    for n in range(ROUNDS):
        for who, letters in {"nobody": "", "letters": "abcdefg", "spaces": " "}.items():
            for when in ("from before it opens", "once it is open"):
                switch_to(shell); c.act(app.id, ("type", "Email", "here")); u.SetWindowPos(t.HWND(main), None, 0, 0, 0, 0, 0x13); r = t.RECT(); u.GetWindowRect(t.HWND(field), ctypes.byref(r)); click((r.left + r.right) // 2, (r.top + r.bottom) // 2); time.sleep(.3)
                if u.GetForegroundWindow() != main: sys.exit(f"their window isn't in front, so this shows nothing: {title()!r}, and under the click {under((r.left + r.right) // 2, (r.top + r.bottom) // 2)}")
                before, person = len(app.rows()), letters and when.startswith("from") and Person(letters); time.sleep(.3); steps = []
                def act(*step): began = now(); steps.append((step[0], began, c.act(app.id, step)[1], now()))
                act("click", "Rename…"); time.sleep(.3)
                if letters and not person: person = Person(letters); time.sleep(.2)
                act("type", "New name", f"Uwe{n}"); time.sleep(.3); act("click", "Use this name"); time.sleep(.3)
                if person: person.on = False; person.join(); time.sleep(.2)
                last, keys = title(), person.keys if person else []; after = c.look(app.id)[1]; rows = app.rows()[before:]; zero = steps[0][1]; ms = lambda at: round(at - zero)
                named = [r["value"] for r in rows if r["what"] == "renamed"]; said = "\n".join(s[2] for s in steps) + after.split("<window")[0]; told = "A key of the person's" in said
                into = collections.Counter(k[3] for k in keys); during = [(ms(k[0]), k[1], k[3]) for k in keys if any(s[1] <= k[0] <= s[3] for s in steps[1:])]
                email = their(rows, "changed", "Email"); arrived = max(0, len(email) - 4)
                closed = [r["at"] / 1000 for r in rows if r["what"] in ("renamed", "pressed") and r["control"] in ("New name", "Cancel")]; early = bool(closed) and closed[0] < steps[2][1]
                mixed = bool(named) and named != [f"Uwe{n}"]
                kind = "their key closed the dialog" if early else "nothing was renamed" if not named else "their keys are in the name" if mixed else "renamed as asked"
                seen[who, when, kind, "told of a key" if told else "not told", "a step failed" if any("FAILED" in s[2] for s in steps[1:]) else "no step failed", "front changed: " + last if last != MAIN else "their window in front at the end"] += 1
                print(f"--- {who}, {when}, {n}: {len(keys)} keys sent; {arrived} arrived in their field; as each went the focus was in {dict(into)}; renamed {named}; {kind}; told {told}; in front at the end {last!r}\n  steps, ms: {[(s[0], ms(s[1]), ms(s[3])) for s in steps]}\n  their keys within the last two steps: {during}\n  the app: {[(ms(r['at'] / 1000), r['what'], r['control'], (r['value'] if not isinstance(r['value'], str) else r['value'][-24:])) for r in rows if r['what'] not in ('key',) and r['control'] != 'Email']}\n  in front, as it changed: {[(ms(a[0]), a[2]) for z, a in zip([None, *keys], keys) if not z or z[2] != a[2]]}")
                for s in steps[1:]: print("  | " + s[2][:330].replace("\n", " / "), flush=True)
                if 'dialog "Rename"' in after: switch_to(shell); c.act(app.id, ("click", "Cancel")); time.sleep(.3)
finally: app.close(); mcp.stop()
print(f"\n### {NAME}")
for k, v in sorted(seen.items()): print("| " + " | ".join(k) + f" | {v} |")
