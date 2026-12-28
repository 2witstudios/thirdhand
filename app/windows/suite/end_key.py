"""An agent left a menu open. The person clicks in another window of that app and presses End: where does that key go? The app writes down each End it gets, and
in which part. With no menu, with one the agent opened, and with one the person opened themselves, which says whether it is the toolkit's way.

  end_key.py APP [ROUNDS]     winforms, wpf or winui
"""
import collections, ctypes, os, pathlib, random, sys, time
import here, mcp
from order import Order, t, u
from typist import click, find_field, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 360
c = mcp.start(full=True); app = check.App(NAME); order = Order(u.FindWindowW(None, f"Proof {NAME}")); table, odd, spot, began = collections.defaultdict(collections.Counter), [], None, time.time()
class Info(ctypes.Structure): _fields_ = [("size", t.DWORD), ("flags", t.DWORD), *[(n, t.HWND) for n in ("active", "focus", "capture", "menu", "move", "caret")], ("box", t.RECT)]
def cls(h): b = ctypes.create_unicode_buffer(80); h and u.GetClassNameW(t.HWND(h), b, 80); return b.value
def focus(): i = Info(ctypes.sizeof(Info)); u.GetGUIThreadInfo(u.GetWindowThreadProcessId(t.HWND(u.FindWindowW(None, "Theirs")), None), ctypes.byref(i)); return f"focus {cls(i.focus)[:30]}, capture {cls(i.capture)[:30]}, flags {i.flags}"
def key(vk, extended=0): s = u.MapVirtualKeyW(vk, 0); u.keybd_event(vk, s, extended, 0); u.keybd_event(vk, s, extended | 2, 0)
def value(): return next((r["value"] for r in reversed(app.rows()) if r["control"] == "Theirs" and r["what"] == "changed"), "")
def opened(by):
    if by == "nobody": return True
    if by == "the agent": return any("Refresh" in c.act(app.id, ("click", "Actions"))[1] for _ in range(2))
    r = t.RECT(); u.GetWindowRect(t.HWND(u.FindWindowW(None, f"Proof {NAME}")), ctypes.byref(r)); click(r.left + 40, r.top + DOWN); time.sleep(.3); return "Refresh" in c.look(app.id)[1]
try:
    field = find_field(app); click(*field); time.sleep(.3)
    for letter in "ABCDEFGHIJKLMNOPQRSTUVWXYABCDEFG": key(ord(letter)); time.sleep(.02)
    DOWN = 0
    for down in range(34, 70, 4):  # where the menu is to a mouse
        DOWN = down
        if opened("the person"): break
    else: print("the person's own menu wasn't met", flush=True); DOWN = 0
    for n in range(ROUNDS):
        if time.time() - began > 400: break
        by = ("the agent", "nobody", "the agent", "the person")[n % 4]; gap = random.uniform(.02, .15)
        if by == "the person" and not DOWN: continue
        order.leave(); is_open = opened(by); 
        if by != "the person" and title() != "Else": odd.append(f"round {n}: they weren't elsewhere but in {title()}")
        was = value(); before = len(app.rows()); click(*field); time.sleep(gap); there = focus(); key(35, 1); time.sleep(.15); key(ord("X")); time.sleep(.15); now = value(); rows = app.rows()[before:]
        ends = [r["control"] for r in rows if r["what"] == "end"] or ["NOWHERE in the app"]; arrived = len(now) == len(was) + 1; last = now.endswith("x") and now[:-1] == was
        if arrived: key(8); time.sleep(.05)
        step = 20 * int(gap * 1000 // 20); how = "didn't open" if not is_open else "x at the end" if last else "x where they clicked" if arrived else "x LOST"
        table[by, step][how, "End to: " + ", ".join(ends)] += 1
        if is_open and not last: odd.append(f"round {n}, {by}'s menu, End {gap * 1000:.0f} ms after the click, {there}: {how}, End to {ends}; front {title()}; rows {[(r['what'], r['control'], str(r['value'])[-12:]) for r in rows]}")
finally: order.close(); app.close(); mcp.stop()
print(f"\n### {NAME}, {n + 1} rounds\n\n| Who opened a menu | End after the click, ms | What came of it | Times |\n|---|---|---|---|")
for (by, step), of in sorted(table.items()):
    for (how, ends), k in of.items(): print(f"| {by} | {step} to {step + 20} | {how}; {ends} | {k} |")
total = collections.Counter()
for (by, _), of in table.items():
    for (how, _), k in of.items(): total[by, how] += k
print("TOTAL", dict(total)); [print("ODD", o) for o in odd[:12]]; print(len(odd), "odd")
