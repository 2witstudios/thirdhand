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
NAME, _, SEEN = sys.argv[1].partition("-")
if SEEN:
    # The browser's own policy, as an administrator could set it for this computer: windows aren't looked at for being covered. Only on this hosted machine.
    import winreg
    for path in (r"SOFTWARE\Policies\Google\Chrome", r"SOFTWARE\Policies\Microsoft\Edge"):
        with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, path) as key: winreg.SetValueEx(key, "WindowOcclusionEnabled", 0, winreg.REG_DWORD, 0)
    print("SET WindowOcclusionEnabled = 0 for Chrome and Edge", flush=True)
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
table, woke = {}, []
def lies(): """Whether the app's window is still where it was, and shown."""; h, r = window(), ctypes.wintypes.RECT(); u.GetWindowRect(ctypes.c_void_p(h), ctypes.byref(r)); return (r.left, r.top, r.right, r.bottom, "minimised" if u.IsIconic(ctypes.c_void_p(h)) else "open")
def phase(when, n):
    is_so = {"locked": lambda: session.flags() == 0 and session.desktop() == "error 5", "screen off": lambda: session.SCREEN["now"] == "off"}.get(when.split(" for")[0], lambda: True)
    print(f"\n== {when}: {session.state()}; the window {lies()}", flush=True); was = is_so(); ok, out, ms = c.look(app.id); proven = was and is_so()
    print(f"LOOK {when}: {'worked' if ok else 'FAILED'}, {ms} ms, {len(out.splitlines())} lines, the form is in it: {'Save' in out and 'Full name' in out}{'' if ok and 'Save' in out else ': ' + short(out)}", flush=True)
    table.setdefault("look", {})[when] = ("" if proven else f"SAYS NOTHING, it wasn't {when}: ") + ("reads it" if ok and "Save" in out and "Full name" in out else "doesn't")
    was, seen = is_so(), session.colours(window()); print(f"PICTURE {when}, so before {was} and after {is_so()}: {seen}", flush=True)
    plan = ("Team", "Enterprise", "Free")[n % 3]
    for name, do, heard in [
        ("press (Invoke)", [("click", "Save")], lambda r: r["what"] == "saved"),
        ("set a value", [("type", "Full name", f"Ada {n}")], lambda r: r["what"] == "changed" and r["value"] == f"Ada {n}"),
        ("tick", [("click", "Newsletter")], lambda r: r["what"] == "changed" and r["control"] == "Newsletter"),
        ("choose", [("choose", "Plan", plan)], lambda r: r["what"] == "changed" and r["value"] == plan),
        ("row", [("click", f"Parcel {1002 + n}")], lambda r: r["what"] == "selected"),
        ("menu", [("menu", "Actions > Refresh")], lambda r: r["what"] == "menu"),
        ("keys", [("click", "Email"), ("press", "z")], lambda r: r["control"] == "Email" or r["what"] == "key"),
        *([("press, and wait for what comes 0.8 s later", [("click", "Check"), ("wait", "All is well")], lambda r: r["what"] == "answered"),
           ("a value once more", [("type", "Full name", f"Eva {n}")], lambda r: r["what"] == "changed" and r["value"] == f"Eva {n}"),
           ("the page's own menu, by clicks", [("click", "Actions"), ("click", "Refresh")], lambda r: r["what"] == "menu"),
           ("a dialog of the page: open, fill in, close", [("click", "Rename…"), ("type", "New name", f"Nova {n}"), ("click", "Use this name")], lambda r: r["what"] == "renamed" and r["value"] == f"Nova {n}")] if NAME in ("web", "edge") else []),
        ("front", [("front",)], None)]:
        if when == "screen off" and not is_so(): woke.append(name); session.screen_off()
        was = is_so(); before = len(app.rows()); ok, out, ms = c.act(app.id, *do); still = is_so(); time.sleep(.4); got = heard and [r for r in app.rows()[before:] if heard(r)]; late = ""
        if heard and not got:  # it may only be late: what nobody hears for 5 s more didn't happen
            t = time.time(); session.until(lambda: any(heard(r) for r in app.rows()[before:]), 5); late = f" at first, but {time.time() - t + .4:.1f} s after the answer" if any(heard(r) for r in app.rows()[before:]) else " for 5 s"
        how = "confirmed" if "confirmed:" in out and "NOT CONFIRMED" not in out else "sent" if "SENT" in out else "refused" if "REFUSED" in out else "failed" if "FAILED" in out else "?"
        proven = was and (still or when == "screen off")
        table.setdefault(name, {})[when] = ("" if proven else f"SAYS NOTHING, it wasn't {when}: ") + ("" if still else "[it woke the screen] " if when == "screen off" else "") + how + ("" if heard is None else ", the app heard it" if got else f", the app heard NOTHING{late}")
        print(f"STEP {when} | so before {was}, right after {still} | {name} | {how} | heard {None if heard is None else len(got)} | {ms} ms | {short(out)}", flush=True); print(f"  what a look says now: {[l.strip() for l in c.look(app.id)[1].splitlines() if any(w in l for w in ('Full name', 'Newsletter', 'Plan', 'Notes', 'Saved', 'All is well', 'Renamed', 'New name'))][:9]}", flush=True) if late else None; print(f"  after: {session.state()}", flush=True)
    if NAME in ("web", "edge") and '"New name"' in c.look(app.id)[1]: print("  the dialog was left open:", short(c.act(app.id, ("click", "Cancel"))[1]), flush=True)
    keys = [hex(v) for v in range(8, 255) if u.GetAsyncKeyState(v) & 0x8000]; print(f"LEFT {when}: keys held down: {keys}; the form: {[l.strip() for l in c.look(app.id)[1].splitlines() if any(w in l for w in ('Full name', 'Email', 'Plan', 'Newsletter'))][:5]}", flush=True)
try:
    print("SIGNS IN BY ITSELF", session.signs_in_by_itself(off=True), flush=True); session.touched(); phase("as usual", 0)
    session.touched()
    if session.screen_off(): phase("screen off", 1); session.screen_on()
    else: print("CAN'T: this machine's screen doesn't go off", flush=True)
    session.touched()
    if session.lock() and session.holds(6): phase("locked", 2)
    else: print("CAN'T: this machine doesn't lock, or doesn't stay so", flush=True)
    if session.flags() == 0: phase("locked for a while", 3)
finally:
    print(f"\nEND {session.state()}; the window {lies()}; steps before which the screen had come on: {woke}\n\n### {NAME}\n"); whens = list(dict.fromkeys(w for row in table.values() for w in row)); print("| | " + " | ".join(whens) + " |\n|---" * 1 + "|---" * len(whens) + "|")
    for name, row in table.items(): print(f"| {name} | " + " | ".join(row.get(w, "") for w in whens) + " |")
    app.close(); mcp.stop()
