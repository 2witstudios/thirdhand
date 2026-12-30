"""The person who types in their own window of an app, "Theirs", while an agent works in another window of it. The app writes down what arrives there."""
import collections, ctypes, sys, threading, time
from order import t, u
u.SetProcessDPIAware()
def title(): text = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(u.GetForegroundWindow()), text, 99); return text.value
def under(x, y):
    """The title and the kind of the window that lies there."""
    u.WindowFromPoint.argtypes, u.WindowFromPoint.restype, u.GetAncestor.restype = [t.POINT], ctypes.c_void_p, ctypes.c_void_p
    top = t.HWND(u.GetAncestor(t.HWND(u.WindowFromPoint(t.POINT(x, y))), 2)); text, kind = ctypes.create_unicode_buffer(99), ctypes.create_unicode_buffer(99)
    u.GetWindowTextW(top, text, 99); u.GetClassNameW(top, kind, 99); return text.value, kind.value
def whose(app):
    """The window in front: its kind, whose it is and whether it has a title, but not which."""
    h = u.GetForegroundWindow()
    if not h: return "nothing"
    kind, p, k = ctypes.create_unicode_buffer(99), t.DWORD(), ctypes.windll.kernel32; u.GetClassNameW(t.HWND(h), kind, 99); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p)); path, n = ctypes.create_unicode_buffer(600), t.DWORD(600)
    k.OpenProcess.restype = ctypes.c_void_p; of = ctypes.c_void_p(k.OpenProcess(0x1000, False, p.value)); k.QueryFullProcessImageNameW(of, 0, path, ctypes.byref(n)); k.CloseHandle(of); at = path.value.lower()
    owner = "the app's" if p.value == app else "ours" if at.endswith("thirdhand.exe") or at.endswith("at-full.exe") else "the system's" if at.startswith("c:\\windows\\") else "another's" if at else "nobody can say whose"
    return f"{kind.value}, {owner}, {'with' if u.GetWindowTextLengthW(t.HWND(h)) else 'without'} a title"
def click(x, y): u.SetCursorPos(x, y); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0)

class Person(threading.Thread):
    """Types letters, some eleven a second, and never a z: that is the agent's. Notes each window that was in front meanwhile, and when each letter went."""
    def __init__(self, app=None, letters="abcdefghijklmnopqrstuvwxy"): super().__init__(daemon=True); self.letters = letters; self.typed, self.on, self.front, self.app, self.saw, self.began = "", True, collections.Counter(), app, [], time.time(); self.start()
    def note(self, letter=""):
        """What is in front now, if that is new or a letter goes."""
        if self.app and ((now := whose(self.app)) != (self.saw[-1][2] if self.saw else None) or letter): self.saw.append((round((time.time() - self.began) * 1000), letter, now))
    def run(self):
        while self.on:
            letter = self.letters[len(self.typed) % len(self.letters)]; key = ord(letter.upper()); self.typed += letter; self.note(letter)
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0)
            for _ in range(10): self.front[title()] += 1; self.note(); time.sleep(.006)
    def stop(self): self.on = False; self.join(); time.sleep(.2); return self

def find_field(app):
    """Where the field is that they type in, wherever this toolkit draws it: the letters show whether it was met. Something of the machine's own can
    lie over their window as the app opens, once GitHub's console on Server 2025. So it is laid on top first, without the front."""
    theirs = t.HWND(u.FindWindowW(None, "Theirs")); u.SetWindowPos(theirs, None, 0, 0, 0, 0, 0x13)
    began, box = time.time(), t.RECT(); there = u.GetWindowRect(theirs, ctypes.byref(box)); met = collections.Counter()
    for y in range(box.top + 34, box.bottom - 8, 6):
        before = len(app.rows()); click(box.left + 60, y); time.sleep(.1); met[under(box.left + 60, y), title()] += 1; u.keybd_event(65, 0, 0, 0); u.keybd_event(65, 0, 2, 0); time.sleep(.15)
        if any(r["control"] == "Theirs" for r in app.rows()[before:]): return box.left + 60, y
    print(f"their window: {bool(there)}, {box.left, box.top, box.right, box.bottom}; searched for {time.time() - began:.1f} s; what lay under the clicks, and what was in front after them: {dict(met)}; what the app wrote: {app.rows()[-3:]}", flush=True)
    sys.exit("the person's own field wasn't found: this shows nothing")
def into(field):
    """They click in it, and go to the end."""
    click(*field); time.sleep(.05); u.keybd_event(35, u.MapVirtualKeyW(35, 0), 1, 0); u.keybd_event(35, u.MapVirtualKeyW(35, 0), 3, 0); time.sleep(.2)
def shown(rows): return next((r["value"] for r in reversed(rows) if r["control"] == "Theirs"), "")
ELSEWHERE = []
def arrived(before, after, typed):
    """Every letter once and in order, after what was there. The app notes the last 200. In WinUI an End pressed right after the click that closes a menu can count
    before that click, and then their letters go where they clicked: see crates/windows/FINDINGS.md. So one such round is let pass in a job, if nothing else changed. With a
    second one it is most likely us who moved their cursor. Further back than the app notes, nothing can be said."""
    was, now = shown(before), shown(after)
    new = sum(r["control"] == "Theirs" and r["what"] == "changed" for r in after[len(before):])  # one for each letter: their text repeats itself, so that alone can look right, also if nothing arrived
    at = next((n for n in range(len(was) + 1) if (n == 0 and (new or not typed) or n + len(typed) <= 200 and new >= len(typed)) and now == (was[:len(was) - n] + typed + was[len(was) - n:])[-200:]), None)
    if at: ELSEWHERE.append(at); print(f"their cursor stood {at} letters before the end", "(known gap, let pass once)" if len(ELSEWHERE) == 1 else "", flush=True)
    return at == 0 or at is not None and len(ELSEWHERE) == 1
