"""What a Windows app saves after a text was written from behind into a field that is bound to its data. By default such a field
hands its text over only once the focus leaves it (WPF, WinUI), or once it is validated (Windows Forms).

  bound.py hands APP ROUNDS    our own hands write in it and press Save, as an agent would. Red if an old value was saved and the answer didn't say that this may be
  bound.py ways APP ROUNDS     which ways reach the app, and what each costs the person: in another app, and in another window of the same one
  bound.py lend APP ROUNDS     the person is in another window of the same app, which is lent the keyboard for a moment and then theirs is brought back. While they type on without
                               a break, which is the worst case, and after 1.0 s without a key of theirs
  bound.py risks APP ROUNDS    the same lending, by asking for their window, at any moment between two of their keys, with Space and Return among them and a button next: does one press it?
                               And where Alt+Tab takes them afterwards, and whether what they type once they are back arrives
  bound.py leave APP ROUNDS    where the focus can go once the text is written, with the person in another app: on to a button, a radio button or a list, which must do nothing by it,
                               or to the window, also where the field is the only one. And a field that brings up a message when it is left

APP: wpf, winui, winforms. The app's own record decides. Hosted Windows machines only; `ways` and `lend` need `pip install comtypes`.
"""
import collections, ctypes, json, os, pathlib, random, re, sys, threading, time
from ctypes import wintypes as t
HERE = pathlib.Path(__file__).resolve().parent; mode, name, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3])
if mode != "hands":  # before the paths below: bench has a typing.py of its own
    from comtypes.client import CreateObject, GetModule
    GetModule("UIAutomationCore.dll")
    import comtypes.gen.UIAutomationClient as U
os.environ["PROOF_WINDOW"] = "bound"; sys.path[:0] = [str(HERE / "rivals")]
from run import HOSTED, App, Witness, here
from routes import TOOLS

SAID = r"may (not have noticed|still have the old)"  # how an answer says that the field may not have handed its text over
KEPT = HERE.parent / "build/bound.jsonl"; KEPT.parent.mkdir(exist_ok=True)
def keep(rows): KEPT.open("a", encoding="utf-8").writelines(json.dumps({"app": name, **r}, ensure_ascii=False) + "\n" for r in rows)
def saved(app, before):
    end = time.time() + 1.5
    while True:
        if got := next((r["value"] for r in app.rows()[before:] if r["what"] == "saved"), None): return got
        if time.time() > end: return {}
        time.sleep(.02)

def hands():
    """In turn "City", which hands over late, is written first and last before Save."""
    app, tool, rows = App(name, witnessed=True), TOOLS["thirdhand-new"](), []; w = Witness(1)
    try:
        time.sleep(1.5)
        for n in range(rounds):
            city, street = f"Porto {n}", f"Elm Street {n}"; steps = [("type", "City", city), ("type", "Street", street)][::-1 if n % 2 else 1]; before = len(app.rows())
            w.step(f"round {n}"); answer = tool.once(app, *steps, ("click", "Save")); got = saved(app, before)
            rows.append({"n": n, "last": bool(n % 2), "city": got.get("city"), "right": got.get("city") == city, "street right": got.get("street") == street, "pressed": bool(got), "said": bool(re.search(SAID, answer)), "answer": answer, "trace": tool.trace()})
        w.step("nothing"); time.sleep(.5); report = w.end()
    finally: w.p.kill(); tool.close(); app.close()
    keep(rows); print("| App | City was written | Rounds | Save was pressed | City as written was saved | An older City was saved | The answer said so | Street, which hands over at once, was right |\n" + "|---" * 8 + "|")
    for last in (False, True):
        rs = [r for r in rows if r["last"] == last]; n = lambda f: sum(map(bool, map(f, rs)))
        print(f"| {name} | {'just before Save' if last else 'before Street'} | {len(rs)} | {n(lambda r: r['pressed'])} | {n(lambda r: r['right'])} | {n(lambda r: r['pressed'] and not r['right'])} | {n(lambda r: r['said'])} | {n(lambda r: r['street right'])} |")
    print("saved instead:", dict(collections.Counter(r["city"] for r in rows if r["pressed"] and not r["right"]).most_common(3))); print("one answer:\n" + rows[0]["answer"][:900])
    print("lost of the person's:", [l["what"] for l in report["lost"]][:5] or "nothing", "of", report["did"]["keys"], "keys")
    if not all(r["pressed"] and r["street right"] for r in rows): return "Save or Street went wrong, which has nothing to do with the binding: this shows nothing"
    return f"{silent} times an old value was saved, and the answer didn't say so" if (silent := sum(not r["right"] and not r["said"] for r in rows)) else 0

u = ctypes.WinDLL("user32"); u.FindWindowW.restype = u.GetForegroundWindow.restype = t.HWND; u.SetProcessDPIAware()
def title(): text = ctypes.create_unicode_buffer(99); u.GetWindowTextW(t.HWND(u.GetForegroundWindow()), text, 99); return text.value
class Typist(threading.Thread):
    """Types letters, some eleven a second."""
    def __init__(self, bursts=False): super().__init__(daemon=True); self.typed, self.on, self.bursts = 0, True, bursts and random.Random(bursts)
    def run(self):
        while self.on:
            if self.bursts and self.typed and self.typed % 7 == 0:  # a pause that may be too short, or end just as the keyboard is lent
                end = time.time() + self.bursts.uniform(.7, 2)
                while self.on and time.time() < end: time.sleep(.005)
                if not self.on: return
            key = 65 + self.typed % 26; self.typed += 1
            u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(.03); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0); time.sleep(.06)

class Last(ctypes.Structure): _fields_ = [("size", t.UINT), ("at", t.DWORD)]
def still():
    last = Last(8); u.GetLastInputInfo(ctypes.byref(last)); return ((ctypes.windll.kernel32.GetTickCount() - last.at) & 0xFFFFFFFF) / 1000

def lend():
    uia = CreateObject(U.CUIAutomation8, interface=U.IUIAutomation2); uia.AutoSetFocus = False; os.environ["PROOF_BESIDE"] = "1"; bad = 0; u.SetForegroundWindow.argtypes = [t.HWND]
    def find(h, what): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30005, what))
    def pattern(e, number, kind): return e.GetCurrentPattern(number).QueryInterface(kind)
    def older(e): return pattern(e, 10018, U.IUIAutomationLegacyIAccessiblePattern)
    print("| App | Their window is brought back by | They | Tries | City as written was saved | Their window was in front again | Away for, ms: median, 9 in 10, most | They typed | Didn't reach their window | Tries with one | Of those in ours | Tries with a letter of theirs in what was saved | Refused | No pause came |\n" + "|---" * 14 + "|")
    for how in ("the older focus on what had it", "asking for the window"):
        for bursts in (False, True):
            app, rows = App(name, witnessed=True), []; time.sleep(1.5); h, theirs = u.FindWindowW(None, f"Proof {name}"), u.FindWindowW(None, "Theirs"); r = t.RECT(); u.GetWindowRect(t.HWND(theirs), ctypes.byref(r))
            try:
                for n in range(rounds):
                    u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2 + 20); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
                    # All that takes long is looked up before, as our hands would.
                    text, before, wrong, away, waited = f"Porto {n}", len(app.rows()), "", None, True; had, city, street = uia.GetFocusedElement(), find(h, "City"), find(h, "Street")
                    into, value, on, back = older(city), pattern(city, 10002, U.IUIAutomationValuePattern), older(street), older(had)
                    p = Typist(n + 1 if bursts else False); p.start(); time.sleep(.3); end = time.time() + 6
                    while bursts and (waited := still() >= 1) is False and time.time() < end: time.sleep(.002)
                    if waited:
                        began = time.perf_counter()
                        try:
                            into.Select(1); value.SetValue(text); on.Select(1)
                            back.Select(1) if how.startswith("the older") else u.SetForegroundWindow(theirs)
                            while title() != "Theirs" and time.perf_counter() - began < 1: time.sleep(.001)
                            away = round((time.perf_counter() - began) * 1000)
                        except Exception as x: wrong = f"{type(x).__name__} {x}"[:120]
                    time.sleep(1.5); p.on = False; p.join(); time.sleep(.2); front = title()
                    keys = [x["control"] for x in app.rows()[before:] if x["what"] == "key to"]; pattern(find(h, "Save"), 10000, U.IUIAutomationInvokePattern).Invoke(); got = saved(app, before)
                    value.SetValue(""); pattern(street, 10002, U.IUIAutomationValuePattern).SetValue("Main Street")
                    rows.append({"how": how, "bursts": bursts, "n": n, "waited": waited, "wrong": wrong, "away": away, "typed": p.typed, "arrived": keys.count("theirs"), "ours": keys.count("ours"), "front": front, "right": got.get("city") == text, "saved": got, "dirty": bool(got) and got != {"city": text, "street": "Main Street"} and got.get("city") not in ("Lisbon", f"Porto {n - 1}")})
            finally: app.close()
            keep(rows); done = [x for x in rows if x["waited"]]; n = lambda f: sum(map(bool, map(f, done))); aways = sorted(x["away"] for x in done if x["away"] is not None) or [0]
            print(f"| {name} | {how} | {'type, with pauses, and it waits for 1.0 s' if bursts else 'type without a break'} | {len(done)} | {n(lambda x: x['right'])} | {n(lambda x: x['front'] == 'Theirs')} | {aways[len(aways) // 2]}, {aways[int(len(aways) * .9)]}, {aways[-1]} | {sum(x['typed'] for x in done)} | {sum(x['typed'] - x['arrived'] for x in done)} | {n(lambda x: x['typed'] != x['arrived'])} | {sum(x['ours'] for x in done)} | {n(lambda x: x['dirty'])} | {n(lambda x: x['wrong'])} | {len(rows) - len(done)} |", flush=True)
            for x, c in collections.Counter(x["wrong"] for x in rows if x["wrong"]).most_common(2): print(f"  {c}x {x}", flush=True)
    return bad

OTHER = "import tkinter as t; w = t.Tk(); w.title('Else'); w.geometry('300x200+600+400'); w.mainloop()"
def risks():
    uia = CreateObject(U.CUIAutomation8, interface=U.IUIAutomation2); uia.AutoSetFocus = False; os.environ["PROOF_BESIDE"], os.environ["PROOF_BOUND"] = "1", "button"; u.SetForegroundWindow.argtypes = [t.HWND]; dice = random.Random(7)
    def find(h, what): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30005, what))
    def pattern(e, number, kind): return e.GetCurrentPattern(number).QueryInterface(kind)
    def older(e): return pattern(e, 10018, U.IUIAutomationLegacyIAccessiblePattern)
    def tap(key, hold=.03): u.keybd_event(key, u.MapVirtualKeyW(key, 0), 0, 0); time.sleep(hold); u.keybd_event(key, u.MapVirtualKeyW(key, 0), 2, 0)
    def click(h, up=0): r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r)); u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2 + 20); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
    class Person(Typist):
        def run(self):
            while self.on:
                if self.bursts and self.typed and self.typed % 7 == 0:
                    end = time.time() + self.bursts.uniform(.7, 2)
                    while self.on and time.time() < end: time.sleep(.005)
                    if not self.on: return
                key = dice.choice([0x20, 0x0D, *range(65, 71)]); self.typed += 1; tap(key); time.sleep(.06)
    def lent(h, theirs, text):
        city, on = find(h, "City"), older(find(h, "Next")); into, value = older(city), pattern(city, 10002, U.IUIAutomationValuePattern)
        def go():
            began = time.perf_counter(); into.Select(1); value.SetValue(text); on.Select(1); u.SetForegroundWindow(theirs)
            while title() != "Theirs" and time.perf_counter() - began < 1: time.sleep(.001)
            return round((time.perf_counter() - began) * 1000)
        return go
    print("| App | They | Tries | The app was told | Away for, ms: median, most | They typed | Didn't reach their window | Tries with one | The button next was pressed by one | Their window at the end |\n" + "|---" * 10 + "|")
    for bursts in (False, True):
        app, rows = App(name, witnessed=True), []; time.sleep(1.5); h, theirs = u.FindWindowW(None, f"Proof {name}"), u.FindWindowW(None, "Theirs")
        try:
            for n in range(rounds):
                click(theirs); before, go = len(app.rows()), lent(h, theirs, f"Porto {n}"); p = Person(1000 + n if bursts else False); p.start(); time.sleep(.3 + dice.uniform(0, .18)); end = time.time() + 6
                while bursts and still() < 1 and time.time() < end: time.sleep(.002)
                away = go(); time.sleep(.6); p.on = False; p.join(); time.sleep(.2); new = [(x["what"], x["control"], x["value"]) for x in app.rows()[before:]]
                rows.append({"bursts": bursts, "n": n, "away": away, "told": ("bound", "City", f"Porto {n}") in new, "typed": p.typed, "arrived": sum(x[:2] == ("key to", "theirs") for x in new), "ours": [x[2] for x in new if x[:2] == ("key to", "ours")], "pressed": sum(x[0] == "did" for x in new), "front": title()})
        finally: app.close()
        keep(rows); n = lambda f: sum(map(bool, map(f, rows))); away = sorted(r["away"] for r in rows)
        print(f"| {name} | {'type with pauses, and it waits for 1.0 s' if bursts else 'type without a break'} | {len(rows)} | {n(lambda r: r['told'])} | {away[len(away) // 2]}, {away[-1]} | {sum(r['typed'] for r in rows)} | {sum(r['typed'] - r['arrived'] for r in rows)} | {n(lambda r: r['typed'] != r['arrived'])} | {n(lambda r: r['pressed'])} | {n(lambda r: r['front'] == 'Theirs')} |", flush=True)
        print("  what came to ours:", dict(collections.Counter(k for r in rows for k in r["ours"])))
    print("\n| App | Before | Tries | Alt+Tab took them to | Back in theirs after | Of 3 keys then, arrived |\n" + "|---" * 6 + "|"); import subprocess
    for lend_ in (False, True):
        app = App(name, witnessed=True); other = subprocess.Popen([sys.executable, "-c", OTHER]); time.sleep(2.5); h, theirs, els = u.FindWindowW(None, f"Proof {name}"), u.FindWindowW(None, "Theirs"), u.FindWindowW(None, "Else"); rows = []
        try:
            for n in range(12):
                click(els); click(theirs)
                if lend_: lent(h, theirs, f"Porto {n}")(); time.sleep(.3)
                u.keybd_event(0x12, 0x38, 0, 0); tap(9); time.sleep(.1); u.keybd_event(0x12, 0x38, 2, 0); time.sleep(.7); to = title()
                u.keybd_event(0x12, 0x38, 0, 0); tap(9); time.sleep(.1); u.keybd_event(0x12, 0x38, 2, 0); time.sleep(.7); back = title()
                if back != "Theirs": u.SetForegroundWindow(theirs); time.sleep(.5)
                before = len(app.rows()); [tap(65 + k) or time.sleep(.06) for k in range(3)]; time.sleep(.2); rows.append({"alt tab": True, "lent": lend_, "to": to, "back": back, "arrived": sum((x["what"], x["control"]) == ("key to", "theirs") for x in app.rows()[before:])})
        finally: other.kill(); app.close()
        keep(rows); print(f"| {name} | {'the lending' if lend_ else 'nothing'} | {len(rows)} | {dict(collections.Counter(r['to'] for r in rows))} | {sum(r['back'] == 'Theirs' for r in rows)} | {dict(collections.Counter(r['arrived'] for r in rows))} |", flush=True)
    return 0

def leave():
    """In the case of the message each try has an app of its own, and the call its own thread: it may only come back once the message is closed."""
    print("| App | After the field comes | The focus goes on to | Tries | The app was told | What had the focus next did something | A message came | The call took, ms: median, most | It never came back in 3 s | The app was in front, tries | Refused | The person's keys |\n" + "|---" * 12 + "|")
    def go(h, what, text, said):
        import comtypes; comtypes.CoInitialize()
        try:
            uia = CreateObject(U.CUIAutomation8, interface=U.IUIAutomation2); uia.AutoSetFocus = False; root = uia.ElementFromHandle(h)
            def of(e, number, kind): return e.GetCurrentPattern(number).QueryInterface(kind)
            def older(e): return of(e, 10018, U.IUIAutomationLegacyIAccessiblePattern)
            field = root.FindFirst(4, uia.CreatePropertyCondition(30005, "City")); to = root if what == "the window" else root.FindFirst(4, uia.CreatePropertyCondition(30005, what)); began = time.perf_counter()
            older(field).Select(1); of(field, 10002, U.IUIAutomationValuePattern).SetValue(text); older(to).Select(1); said["ms"] = round((time.perf_counter() - began) * 1000)
        except Exception as x: said["wrong"] = f"{type(x).__name__} {x}"[:120]
    for kind, to in (("button", "Next"), ("radio", "Next"), ("list", "Next"), ("button", "the window"), ("only", "the window"), ("checks", "Street")):
        os.environ["PROOF_BOUND"], os.environ["PROOF_BESIDE"] = kind, "0"; alone = kind == "checks"; rows, lost, typed = [], [], 0
        for part in range(min(rounds, 10) if alone else 1):
            app = App(name, witnessed=True); w = Witness(1 + part); time.sleep(1); h = u.FindWindowW(None, f"Proof {name}")
            try:
                for n in range(1 if alone else rounds):
                    before, text, said = len(app.rows()), f"Porto {part + n}", {}; worker = threading.Thread(target=go, args=(h, to, text, said), daemon=True); worker.start(); end, front = time.time() + 3, False
                    while worker.is_alive() and time.time() < end: front |= title() in (f"Proof {name}", "Check"); time.sleep(.002)
                    if alone: time.sleep(1); front |= title() in (f"Proof {name}", "Check")
                    time.sleep(.1); new = [(x["what"], x["value"]) for x in app.rows()[before:]]
                    rows.append({"kind": kind, "to": to, "n": part + n, "told": ("bound", text) in new, "did": [v for x, v in new if x == "did"], "message": any(x == "message" for x, _ in new), "hung": worker.is_alive(), "front": front, "ms": said.get("ms"), "wrong": said.get("wrong", "")})
                time.sleep(.3); report = w.end(); lost += [l["what"][:60] for l in report["lost"]]; typed += report["did"]["keys"]
            finally: w.p.kill(); app.close()
        keep(rows); n = lambda f: sum(map(bool, map(f, rows))); ms = sorted(r["ms"] for r in rows if r["ms"] is not None) or [0]
        print(f"| {name} | {kind} | {to} | {len(rows)} | {n(lambda r: r['told'])} | {n(lambda r: r['did'])} {sorted({d for r in rows for d in r['did']}) or ''} | {n(lambda r: r['message'])} | {ms[len(ms) // 2]}, {ms[-1]} | {n(lambda r: r['hung'])} | {n(lambda r: r['front'])} | {n(lambda r: r['wrong'])} | {typed}, lost {len(lost)} {lost[:3] or ''} |", flush=True)
        for x, c in collections.Counter(r["wrong"] for r in rows if r["wrong"]).most_common(2): print(f"  {c}x {x}", flush=True)
    return 0

def ways():
    uia = CreateObject(U.CUIAutomation8, interface=U.IUIAutomation2); uia.AutoSetFocus = False  # as our hands have it
    def find(h, what): return uia.ElementFromHandle(h).FindFirst(4, uia.CreatePropertyCondition(30005, what))
    def pattern(e, number, kind): return e.GetCurrentPattern(number).QueryInterface(kind)
    def write(h, text): pattern(find(h, "City"), 10002, U.IUIAutomationValuePattern).SetValue(text)
    def focus(h, what): pattern(find(h, what), 10018, U.IUIAutomationLegacyIAccessiblePattern).Select(1)
    def press(h): pattern(find(h, "Save"), 10000, U.IUIAutomationInvokePattern).Invoke()
    all_ = {"nothing": lambda h, x: None, "the text": lambda h, x: write(h, x), "the older focus, the text": lambda h, x: (focus(h, "City"), write(h, x)),
            "the older focus, the text, the older focus to the next": lambda h, x: (focus(h, "City"), write(h, x), focus(h, "Street")), "the text, the older focus, the older focus to the next": lambda h, x: (write(h, x), focus(h, "City"), focus(h, "Street"))}
    long = "the older focus, the text, the older focus to the next"; bad = 0
    def tries(way, beside):
        nonlocal bad
        os.environ["PROOF_BESIDE"] = "1" if beside else "0"; app = App(name, witnessed=True); w = None if beside else Witness(1); rows = []; time.sleep(1.5); h = u.FindWindowW(None, f"Proof {name}")
        try:
            if beside: r = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW(None, "Theirs")), ctypes.byref(r))
            for n in range(10 if beside and way == "nothing" else rounds):
                before, text, wrong, r_ = len(app.rows()), f"Porto {n}", "", {}
                if beside: u.SetCursorPos((r.left + r.right) // 2, (r.top + r.bottom) // 2 + 20); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3); p = Typist(); had = title(); p.start(); time.sleep(.4)
                began = time.time()
                try: all_[way](h, text)
                except Exception as x: wrong = f"{type(x).__name__} {x}"[:120]
                time.sleep(.05); after = title()
                if beside: time.sleep(max(0, began + 2.5 - time.time())); p.on = False; p.join(); time.sleep(.2); end = title()
                told = any((x["what"], x["value"]) == ("bound", text) for x in app.rows()[before:])
                if beside: keys = [(x["at"] / 1e6 - began, x["control"]) for x in app.rows()[before:] if x["what"] == "key to"]; r_ = {"typed": p.typed, "arrived": sum(c == "theirs" for _, c in keys), "soon": sum(c == "ours" and at < 1 for at, c in keys), "later": sum(c == "ours" and at >= 1 for at, c in keys), "front": [had, after, end]}
                try: press(h)
                except Exception as x: wrong += f" Save: {type(x).__name__} {x}"[:120]
                got = saved(app, before).get("city"); rows.append({"way": way, "beside": beside, "n": n, "told": told, "saved": got, "right": got == text, "wrong": wrong, **r_})
            if w: time.sleep(.3); report = w.end()
        finally: w and w.p.kill(); app.close()
        keep(rows); n = lambda f: sum(map(bool, map(f, rows))); total = lambda k: sum(r[k] for r in rows)
        if beside: cost = f"{total('typed')} typed, {total('arrived')} arrived, {total('soon')} in our window within 1 s, {total('later')} later; another window in front right after {n(lambda r: r['front'][1] != 'Theirs')}, at the end {n(lambda r: r['front'][2] != 'Theirs')}"
        else: cost = f"{report['did']['keys']} typed; lost: {len(report['lost'])} {[l['what'][:50] for l in report['lost']][:3] or ''}"
        print(f"| {name} | {way} | {'another window of this app' if beside else 'another app'} | {len(rows)} | {n(lambda r: r['told'])} | {n(lambda r: r['right'])} | {n(lambda r: r['wrong'])} | {cost} |", flush=True)
        for x, c in collections.Counter(r["wrong"] for r in rows if r["wrong"]).most_common(2): print(f"  {c}x {x}", flush=True)
        if way == "nothing" and beside and total("typed") != total("arrived"): bad = "the person's keys don't arrive even when nothing is done: this shows nothing"
    print("| App | Way | The person is in | Tries | The app was told before Save | City as written was saved | Refused | The person's keys |\n" + "|---" * 8 + "|")
    for way in list(all_)[1:]: tries(way, False)
    for way in ("nothing", "the text", long): tries(way, True)
    return bad

here.put_away(*HOSTED); sys.exit({"hands": hands, "ways": ways, "lend": lend, "leave": leave, "risks": risks}[mode]())
