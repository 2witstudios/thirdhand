"""Row A, the control of the page's own sign: a page in sight with nothing to do, 20 looks. thirdhand looks first, which has the browser keep
its tree. Then only accHitTest of the page's own document is asked, and an answer is told by whether it is the same object, which asks nobody.
T is the button, A the group around it. A proof is T, and then twice A and T again, each after ONE question beside T. usage: signa.py chrome|edge"""
import collections, ctypes, pathlib, re, sys, time
from ctypes import wintypes as w
sys.path[:0] = [str(pathlib.Path(__file__).parent / "web")]
P, HR = ctypes.c_void_p, ctypes.c_long; ole, u = ctypes.oledll.oleacc, ctypes.windll.user32
class Var(ctypes.Structure): _fields_ = [("vt", ctypes.c_ushort), ("a", ctypes.c_ushort * 3), ("p", P), ("q", P)]
class Guid(ctypes.Structure): _fields_ = [("a", ctypes.c_uint32), ("b", ctypes.c_uint16), ("c", ctypes.c_uint16), ("d", ctypes.c_ubyte * 8)]
def guid(s): g = Guid(); ctypes.oledll.ole32.CLSIDFromString(s, ctypes.byref(g)); return g
UNKNOWN, ACC = guid("{00000000-0000-0000-C000-000000000046}"), guid("{618736E0-3C3D-11CF-810C-00AA00389B71}"); SELF = Var(vt=3)
def call(p, slot, *args, kinds=()): return ctypes.WINFUNCTYPE(HR, P, *kinds)(ctypes.cast(ctypes.cast(p, ctypes.POINTER(P))[0], ctypes.POINTER(P))[slot])(p, *args)
def release(p): ctypes.WINFUNCTYPE(ctypes.c_ulong, P)(ctypes.cast(ctypes.cast(p, ctypes.POINTER(P))[0], ctypes.POINTER(P))[2])(p)
def as_(p, what):
    got = P(); hr = call(p, 0, ctypes.byref(what), ctypes.byref(got), kinds=(P, P)); return got.value if hr == 0 else None
class Thing:
    """One object of the page. `me` is who it is: the same for the same object as long as it is held."""
    def __init__(self, acc): self.acc, self.me = acc, as_(acc, UNKNOWN)
    def name(self):
        s = P(); hr = call(self.acc, 10, SELF, ctypes.byref(s), kinds=(Var, P)); t = ctypes.wstring_at(s.value) if hr == 0 and s.value else ""; s.value and ctypes.windll.oleaut32.SysFreeString(s); return t
    def role(self): v = Var(); hr = call(self.acc, 13, SELF, ctypes.byref(v), kinds=(Var, P)); return (v.p or 0) & 0xFFFFFFFF if hr == 0 and v.vt == 3 else None
    def box(self):
        a = [ctypes.c_long() for _ in range(4)]; hr = call(self.acc, 22, *[ctypes.byref(x) for x in a], SELF, kinds=(P, P, P, P, Var)); return tuple(x.value for x in a) if hr == 0 else None
    def children(self):
        n = ctypes.c_long(); call(self.acc, 8, ctypes.byref(n), kinds=(P,)); all_, got = (Var * max(n.value, 1))(), ctypes.c_long(); ole.AccessibleChildren(P(self.acc), 0, n.value, all_, ctypes.byref(got)); out = []
        for v in all_[:got.value]:
            if v.vt == 9 and v.p:
                if a := as_(v.p, ACC): out.append(Thing(a))
                release(v.p)
        return out
def tree(root):
    out, todo = [], [(root, ())]
    while todo and len(out) < 400: one, above = todo.pop(0); out.append((one, above)); todo += [(k, above + (one,)) for k in one.children()]
    return out
def document(window):
    p = P(); ole.AccessibleObjectFromWindow(w.HWND(window), 0xFFFFFFFC, ctypes.byref(ACC), ctypes.byref(p)); return Thing(p.value)
def holds(box, p, by=0): x, y, wide, tall = box; return x - by <= p[0] < x + wide + by and y - by <= p[1] < y + tall + by
class Look:
    """One try to prove that the page answered after this began."""
    def __init__(self, page): self.page, self.said, self.t0, self.pauses, self.asked = page, [], time.perf_counter(), [], 0
    def ms(self): return (time.perf_counter() - self.t0) * 1000
    def ask(self, p, beside=False):
        v = Var(); self.asked += 1; hr = call(self.page.acc, 24, p[0], p[1], ctypes.byref(v), kinds=(ctypes.c_long, ctypes.c_long, P)); a = "failed" if hr else "itself" if v.vt == 3 else "nothing"
        if hr == 0 and v.vt == 9 and v.p: me = as_(v.p, UNKNOWN); a = "T" if me in self.T else "A" if me == self.A.me else "other"; release(me); release(v.p)
        self.said.append(f"{'beside:' if beside else ''}{a}@{self.ms():.0f}"); return a
    def around(self):
        all_ = tree(self.page); t = next(((t, above) for t, above in all_ if t.role() == 43 and t.name().startswith("Option")), None)
        if not t: return "no T"
        self.t, above = t; self.box = self.t.box(); x, y, wide, tall = self.box; self.mid = (x + wide // 2, y + tall // 2)
        self.T = {self.t.me} | {o.me for o, over in all_ if self.t in over}; self.A = next((o for o in reversed(above) if o is not self.page and (b := o.box()) and holds(b, self.mid)), None)
        if not self.A: return "no A"
        within = [b for o, _ in all_ if o is not self.A and o not in above and (b := o.box())]; x, y, wide, tall = self.A.box()
        self.beside = next(((px, py) for py in range(y + 4, y + tall - 4, 8) for px in range(x + 4, x + wide - 4, 8) if not any(holds(b, (px, py), 3) for b in within)), None)
        self.all = all_; return None if self.beside else "no point beside T"
    def flip(self):
        """Steps 2 and 3, begun again with a longer pause until A was seen and then T."""
        for pause in [30, 60, 120] + [250] * 40:
            if self.ms() > 6000: break
            self.ask(self.beside, True); time.sleep(pause / 1000); seen = False; end = self.ms() + 100
            while self.ms() < end:
                a = self.ask(self.mid)
                if a == "A": seen = True
                elif a == "T" and seen: self.pauses.append(pause); return None
                elif a != "T": return f"step 3: {a}"
                time.sleep(.006)
        return "steps 2 and 3: never A, and then T"
    def prove(self):
        if no := self.around(): return "step 0: " + no
        begun = self.ms(); run = 0
        while run < 6:
            a = self.ask(self.mid)
            if a == "A": return "step 1: A before anything was asked beside T"
            if a != "T" and run: return f"step 1: {a} after T"
            run += a == "T"
            if self.ms() - begun > 2000: return "step 1: never T"
            time.sleep(.006)
        for step in ("first", "second"):
            if no := self.flip(): return f"{step} round, {no}"
        now = {o.me for o, _ in tree(self.page)}
        return None if self.t.me in now and self.t.box() == self.box else "step 5: T isn't as it was"
def main(browser):
    import here, mcp
    from web import Web
    if not here.CI: raise SystemExit("this opens a browser. Run it in CI")
    page = Web("signa", **({} if browser == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"})); c = mcp.start(full=True); app = str(page.pid); ctypes.oledll.ole32.CoInitializeEx(None, 0)
    each = ctypes.WINFUNCTYPE(ctypes.c_int, P, P); proven, fails, took, pauses, wrong, notes = 0, collections.Counter(), [], collections.Counter(), 0, []
    def cls(h): b = ctypes.create_unicode_buffer(100); u.GetClassNameW(P(h), b, 100); return b.value
    def every(walk, *of): got = []; walk(*of, each(lambda h, _: bool(got.append(h)) or True), None); return got
    def owner(h): p = w.DWORD(); u.GetWindowThreadProcessId(P(h), ctypes.byref(p)); return p.value
    try:
        end = time.time() + 40
        while "Option 0" not in (seen := c.look(app)[1]):
            if time.time() > end: raise SystemExit(f"the page was never told: {seen[:500]}")
            time.sleep(.2)
        top = next(h for h in every(u.EnumWindows) if owner(h) == page.pid and cls(h) == "Chrome_WidgetWin_1" and u.IsWindowVisible(P(h))); u.SetWindowPos(P(top), None, 60, 60, 900, 560, 0x10); time.sleep(4)
        for k in range(1, 21):
            n = len(page.posts); page.goes.put(str(k)); end = time.time() + 5
            while not any(s["what"] == "changed" for _, s in page.posts[n:]) and time.time() < end: time.sleep(.01)
            time.sleep(1); inner = next((h for h in every(u.EnumChildWindows, P(top)) if cls(h) == "Chrome_RenderWidgetHostHWND" and u.IsWindowVisible(P(h))), None)
            if not inner: fails["the inner window is hidden"] += 1; print(f"LOOK {k}: the inner window is hidden", flush=True); continue
            look = Look(document(inner)); no = look.prove(); told = look.t.name() if hasattr(look, "t") else None; fails[no] += bool(no); proven += not no
            if not no: took.append(look.ms()); pauses.update(look.pauses); wrong += told != f"Option {k}"
            print(f"LOOK {k}: {'PROVEN' if not no else 'NOT KNOWN, ' + no}; {look.ms():.0f} ms, asked {look.asked} times, pauses that worked {look.pauses}, it is {told!r}; {' '.join(look.said[:40])}", flush=True)
        n = len(page.posts); page.goes.put("99"); time.sleep(1); felt = [s["felt"] for _, s in page.posts[n:]]
    finally: mcp.stop(); page.close()
    took.sort(); print(f"SUM {browser}: {proven} of 20 proven, {wrong} of them with an old name; not known: {dict(+fails)}; pauses that worked: {dict(pauses)}; took {took and [round(took[0]), round(took[len(took) // 2]), round(took[-1])]} ms (shortest, middle, longest); the page felt {felt[-1:]}")
    sys.exit(proven < 18 or wrong > 0)
if __name__ == "__main__": main(sys.argv[1])
