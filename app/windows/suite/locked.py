"""What an agent can still do in an app while the screen is off, and while the person has locked the computer. The app's own log says what
arrived. Nothing here gets round a lock, and nothing unlocks it: the machine is thrown away.

  locked.py APP     win32, winforms, wpf, winui, web (Chrome) or edge
"""
import ctypes, os, pathlib, re, sys, time
import here, mcp, session
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME = sys.argv[1]
if NAME == "edge": up = here.chrome_up; here.chrome_up = lambda profile, url: up(profile, url, "Microsoft/Edge/Application/msedge.exe")
c = mcp.start(full=True); app = check.App("web" if NAME == "edge" else NAME)
u = ctypes.windll.user32
def window():
    """The app's largest window."""
    best = [0, 0]
    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    def each(h, _):
        p, r = ctypes.c_ulong(), ctypes.wintypes.RECT(); u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)); u.GetWindowRect(ctypes.c_void_p(h), ctypes.byref(r)); size = (r.right - r.left) * (r.bottom - r.top)
        if p.value == int(app.id) and u.IsWindowVisible(ctypes.c_void_p(h)) and size > best[0]: best[:] = size, h
        return True
    u.EnumWindows(each, None); return best[1]
short = lambda out: re.sub(r"\s+", " ", out.split("Window now")[0])[:330]
table = {}
def phase(when, n):
    print(f"\n== {when}: {session.state()}", flush=True); t = time.time(); ok, out, ms = c.look(app.id)
    print(f"LOOK {when}: {'worked' if ok else 'FAILED'}, {ms} ms, {len(out.splitlines())} lines, the form is in it: {'Save' in out and 'Full name' in out}{'' if ok and 'Save' in out else ': ' + short(out)}", flush=True)
    table.setdefault("look", {})[when] = "reads it" if ok and "Save" in out and "Full name" in out else "doesn't"
    print(f"PICTURE {when}: {session.colours(window())}", flush=True)
    plan = ("Team", "Enterprise", "Free")[n % 3]
    for name, do, heard in [
        ("press (Invoke)", [("click", "Save")], lambda r: r["what"] == "saved"),
        ("set a value", [("type", "Full name", f"Ada {n}")], lambda r: r["what"] == "changed" and r["value"] == f"Ada {n}"),
        ("tick", [("click", "Newsletter")], lambda r: r["what"] == "changed" and r["control"] == "Newsletter"),
        ("choose", [("choose", "Plan", plan)], lambda r: r["what"] == "changed" and r["value"] == plan),
        ("row", [("click", f"Parcel {1002 + n}")], lambda r: r["what"] == "selected"),
        ("menu", [("menu", "Actions > Refresh")], lambda r: r["what"] == "menu"),
        ("keys", [("click", "Email"), ("press", "z")], lambda r: r["control"] == "Email" or r["what"] == "key"),
        ("front", [("front",)], None)]:
        before = len(app.rows()); ok, out, ms = c.act(app.id, *do); time.sleep(.4); got = heard and [r for r in app.rows()[before:] if heard(r)]
        how = "confirmed" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent" if "SENT" in out else "refused" if "REFUSED" in out else "failed" if "FAILED" in out else "?"
        table.setdefault(name, {})[when] = how + ("" if heard is None else ", the app heard it" if got else ", the app heard NOTHING")
        print(f"STEP {when} | {name} | {how} | heard {None if heard is None else len(got)} | {ms} ms | {short(out)}", flush=True); print(f"  after: {session.state()}", flush=True)
    keys = [hex(v) for v in range(8, 255) if u.GetAsyncKeyState(v) & 0x8000]; print(f"LEFT {when}: keys held down: {keys}; the form: {[l.strip() for l in c.look(app.id)[1].splitlines() if any(w in l for w in ('Full name', 'Email', 'Plan', 'Newsletter'))][:5]}", flush=True)
try:
    phase("as usual", 0)
    if session.screen_off(): phase("screen off", 1); session.screen_on()
    else: print("CAN'T: this machine's screen doesn't go off", flush=True)
    if session.lock():
        phase("locked", 2); time.sleep(20); phase("locked for a while", 3)
    else: print("CAN'T: this machine doesn't lock", flush=True)
finally:
    print(f"\nEND {session.state()}\n\n### {NAME}\n"); whens = list(dict.fromkeys(w for row in table.values() for w in row)); print("| | " + " | ".join(whens) + " |\n|---" * 1 + "|---" * len(whens) + "|")
    for name, row in table.items(): print(f"| {name} | " + " | ".join(row.get(w, "") for w in whens) + " |")
    app.close(); mcp.stop()
