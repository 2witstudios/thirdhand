"""thirdhand is quit in the middle of a call, or ended by force. Red if a key or a mouse button stays held, if it takes longer
than 3 s, or if the app still has the front as thirdhand ends, or the front isn't back with the person's window a second later. They never leave it here. Ended by force it can give nothing back, so then that is only printed.
Keys: an agent presses Shift with a key, for which the app is lent the front, and thirdhand is quit so many ms after the app has come in front.
Mouse: the person drags just as an agent opens a menu over their window, when thirdhand holds their mouse back for a moment.
usage: ends.py winforms [force]   (PROOF is a checkout with the test apps built)"""
import collections, ctypes, os, pathlib, subprocess, sys, threading, time
from ctypes import wintypes as t
import clicks, gestures, here, mcp
if not here.CI: raise SystemExit("this takes the keyboard and the mouse. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
steps = collections.Counter(); u = clicks.u; FORCE = "force" in sys.argv[2:]; bad = []; app = check.App(sys.argv[1]); person = clicks.Person(); time.sleep(1)
def pid_of(h): p = t.DWORD(); u.GetWindowThreadProcessId(t.HWND(h or 0), ctypes.byref(p)); return p.value
def front(): return {person.p.pid: "theirs", int(app.id): "the app"}.get(pid_of(u.GetForegroundWindow()), "another")
def alive(p): return p.poll() is None
def round_(ms, do, how=None):
    """One call, and so many ms after the app came in front for it (or after the hand began) the end. What was in front and whether the call was over as the end was asked for, what was in front once thirdhand had ended and a second later, and what is still held."""
    c = mcp.start(full=True); time.sleep(.1)
    if not c.look(app.id)[0] or not person.front(): return None
    was_told = len(app.rows())
    hub = [p for p in here.pids("at-full") if p != c.p.pid]; assert len(hub) == 1, hub; done = []; saw = []; going = True; began = [0]
    def call():
        try: done.append(c.act(app.id, *do)[0])
        except Exception as e: done.append(type(e).__name__)
    def quits():
        while not began[0] and going:
            if not how and front() == "the app": began[0] = time.perf_counter()
            time.sleep(.0005)
        while time.perf_counter() < began[0] + ms / 1000 and going: pass
        if going: k = ctypes.windll.kernel32; h = k.OpenProcess(0x100001, 0, hub[0]); was, over = front(), bool(done); at = time.perf_counter(); k.TerminateProcess(t.HANDLE(h), 1) if FORCE else subprocess.Popen([mcp.FULL, "quit"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); k.WaitForSingleObject(t.HANDLE(h), 5000); saw.append((was, front(), over, round(time.perf_counter() - at, 2) if k.WaitForSingleObject(t.HANDLE(h), 0) == 0 else None)); k.CloseHandle(t.HANDLE(h))
    ends = threading.Thread(target=quits); ends.start(); hit = None; since = time.time()
    if how:
        def hand(x, y): began[0] = time.perf_counter(); return how(x, y)
        _, hit = clicks.during(person, app, lambda k: k != "SysShadow", gestures.SPOT, call, hand)
    else: call()
    if not began[0]: going = False
    ends.join(); time.sleep(1); c.p.kill()
    if not saw or how and not hit: return None
    # Whether the step under way ended whole, by the app's own record: Shift without End is half of one. Only printed.
    got = [r["value"] for r in app.rows()[was_told:] if r["what"] == ("menu" if how else "key")]; steps["the drag's call" if how else "the keys' call", "over" if saw[0][2] else "under way", f"answered {done[0] if done else 'nothing'}", f"the app got {got or 'nothing'}"] += 1
    return saw[0], front(), gestures.pressed(), gestures.mouse(person, since)
def asking():
    """How long it takes only to start the program and have thirdhand answer: that isn't part of its end."""
    c = mcp.start(full=True); time.sleep(.1); each = []
    for _ in range(9): at = time.perf_counter(); subprocess.run([mcp.FULL, "version"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True); each.append(time.perf_counter() - at)
    c.p.kill(); print(f"to ask thirdhand anything takes {sorted(each)[4]:.3f} s, at most {max(each):.3f} s", flush=True); return sorted(each)[4]
def late(took): return "IT DID NOT END in 5 s" if took is None else f"IT TOOK {took} s" if took > 3 + ASKING else ""
def away(at_end, later): return "" if FORCE else "THE APP STILL HAD THE FRONT as it ended" if at_end == "the app" else "" if later == "theirs" else f"in front a second later: {later}"
def let_go():
    for k in (0x10, 0x11, 0x12): u.keybd_event(k, 0, 2, 0)
    u.mouse_event(4, 0, 0, 0, clicks.MARK)
def says(row, got, least):
    n = sum(got.values()); print(f"SUM {row}: {n} rounds:", *(f"\n   {many} x {what}" for what, many in got.most_common()), flush=True)
    if n < least: bad.append(f"{row}: only {n} rounds count")
try:
    ASKING = 0 if FORCE else asking(); got = collections.Counter(); lent = slowest = 0
    for n in range(50):
        ms = 2 * n; r = round_(ms, [("click", "Email"), ("press", "shift+end")])
        if not r: got["doesn't count"] += 0; print(f"   keys, {ms} ms: doesn't count", flush=True); continue
        (was, at_end, over, took), later, held, _ = r; inside = not over; lent += inside and was == "the app"; slowest = max(slowest, took or 5)
        got[f"{'in' if inside else 'after'} the call; in front as it ended: {at_end}, a second later: {later}; {'STILL HELD' if held else 'nothing held'}{'; ' + late(took) if late(took) else ''}"] += 1
        if held or late(took) or away(at_end, later): bad.append(f"keys, {ms} ms: held {held}, {late(took)}, {away(at_end, later)}"); let_go()
    says("a key with Shift", got, 30); print(f"   the end was asked for {lent} times while the app was lent the front", flush=True)
    if lent < 5: bad.append(f"the front was lent in only {lent} rounds, so this row shows little")
    got = collections.Counter(); drag, _ = gestures.HANDS["drag"]; refresh = [("click", "Newsletter"), ("menu", "Actions > Refresh")]
    for n in range(40):
        ms = 4 * n; r = round_(ms, refresh, gestures.does(drag, None, .03))
        if not r: print(f"   drag, {ms} ms: doesn't count", flush=True); continue
        (was, at_end, over, took), later, held, mouse = r; slowest = max(slowest, took or 5); amiss = gestures.amiss(mouse, drag, "drag")
        got[f"{'after' if over else 'in'} the call; {'STILL HELD' if held else 'nothing held'}; their window: {amiss or ('all of it' if len(mouse) == 2 else 'none of it' if not mouse else mouse)}; in front a second later: {later}"] += 1
        # A press without its release: for that window the button is still held.
        if held or amiss or late(took) or away(at_end, later): bad.append(f"drag, {ms} ms: held {held}, {amiss}, {late(took)}, {away(at_end, later)}"); let_go()
    says("a drag of the person's", got, 15); print(f"   the slowest end took {slowest} s", flush=True)
    for (call, over, said, told), n in sorted(steps.items()): print(f"STEP | {call}, {over} as the end was asked for | {said} | {told} | {n}", flush=True)
finally: let_go(); person.p.terminate(); mcp.stop(); app.close()
print("bad:", *bad, sep="\n   "); sys.exit(bool(bad))
