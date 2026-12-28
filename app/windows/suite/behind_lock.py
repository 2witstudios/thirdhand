"""What a yes from the phone could rely on while the computer is locked: whether a look tells the truth right after the app changed something itself, whether what was
told as done was done by the app's own word, and what becomes of a dialog that opens there. Nothing unlocks it, so what is there afterwards isn't seen here.

  behind_lock.py APP KIND     APP as in locked.py; KIND lock (LockWorkStation) or cut (the session is disconnected, as when a remote connection breaks)
"""
import ctypes, os, pathlib, re, sys, time
import here, mcp, session
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
NAME, KIND = sys.argv[1:3]
if NAME == "edge": up = here.chrome_up; here.chrome_up = lambda profile, url: up(profile, url, "Microsoft/Edge/Application/msedge.exe")
print("SIGNS IN BY ITSELF", session.signs_in_by_itself(off=True), flush=True); session.touched()
c = mcp.start(full=True); app = check.App("web" if NAME == "edge" else NAME); table = {}
short = lambda out: re.sub(r"\s+", " ", out.split("Window now")[0])[:300]
def connection():
    """WTSConnectState: 0 is active, 4 is disconnected."""
    p, n = ctypes.c_void_p(), ctypes.c_ulong(); ok = session.wts.WTSQuerySessionInformationW(None, 0xFFFFFFFF, 8, ctypes.byref(p), ctypes.byref(n)); return int.from_bytes(ctypes.string_at(p, 4), "little") if ok else "error"
def now(): return {"flag": session.flags(), "desktop": session.desktop(), "connection": connection(), "in front": session.front()[:40]}
def field(name):
    line = next((l for l in c.look(app.id)[1].splitlines() if f'field "{name}"' in l), None)
    if line is None: return None
    m = re.search(r'= "(.*)"', line); return m[1] if m else ""
def heard(before, what, seconds=3):
    session.until(lambda: any(r["what"] == what for r in app.rows()[before:]), seconds); return next((r for r in app.rows()[before:] if r["what"] == what), None)
def say(when, name, result, was):
    so = now(); same = (was["flag"], was["desktop"], was["connection"]) == (so["flag"], so["desktop"], so["connection"]); proven = same and (when == "as usual" or was["flag"] == 0 or was["connection"] == 4)
    table.setdefault(name, {})[when] = result if proven else f"SAYS NOTHING: {was} then {so}"; print(f"ROW {when} | {name} | proven {proven} | {result} | {so}", flush=True)
def fill(text): print("  filled:", short(c.act(app.id, ("type", "Note", text))[1])[:120], "->", field("Note"), flush=True)
def phase(when, n):
    was = now(); print(f"\n== {when}: {was}", flush=True)
    # 1. The app empties the field itself, 700 ms after the press, and writes down when. Then what do looks say?
    before = len(app.rows()); ok, out, _ = c.act(app.id, ("click", "Clear after 700 ms")); row = heard(before, "cleared")
    if not row: say(when, "1 the app changes a field itself", f"it never did: {short(out)}", was)
    else:
        t = time.time(); told = []
        while time.time() - t < 12:
            v = field("Note"); told.append((round(time.time() - t, 1), v))
            if v == "": break
            time.sleep(.1)
        say(when, "1 the app changes a field itself", f"the first look says {told[0][1]!r}, the truth is ''; true after {told[-1][0] if told[-1][1] == '' else 'more than 12'} s, {len(told)} looks", was)
    # 2. What was told, against the app's own state, which it writes down as Save is pressed.
    want = {"name": f"Ida {n}", "plan": ("Team", "Enterprise", "Free")[n % 3]}; told = {}
    for key, do in (("name", ("type", "Full name", want["name"])), ("plan", ("choose", "Plan", want["plan"])), ("newsletter", ("click", "Newsletter"))):
        ok, out, ms = c.act(app.id, do); told[key] = "confirmed" if "confirmed:" in out and "NOT CONFIRMED" not in out else "failed" if "FAILED" in out else "sent, not confirmed" if "SENT" in out else short(out)[:80]
    before = len(app.rows()); c.act(app.id, ("click", "Save")); saved = heard(before, "saved"); its = saved["value"] if saved else {}
    want["newsletter"] = n % 2 == 0
    say(when, "2 told, and the app's own state", "; ".join(f"{k}: told {told[k]}, {'was done' if its.get(k) == want[k] else 'was NOT done'}" for k in want) if its else "it never saved", was)
    # 4. A dialog of the app, and the system's own for a file.
    before = len(app.rows()); t = time.time(); ok, out, ms = c.act(app.id, ("click", "Rename…")); back = f"the call came back after {ms} ms ({'FAILED' if 'FAILED' in out else 'sent'})"; seen = session.until(lambda: '"New name"' in c.look(app.id)[1], 5)
    _, filled, _ = c.act(app.id, ("type", "New name", f"Nova {n}"), ("click", "Use this name")); row = heard(before, "renamed"); gone = session.until(lambda: '"New name"' not in c.look(app.id)[1], 5)
    say(when, "4 the app's dialog", f"{back}; {'read' if seen else 'NOT in a look for 5 s'}; {'filled in and closed, the app got ' + repr(row['value']) if row else 'NOT closed: ' + short(filled)}; {'gone' if gone else 'STILL in the look'}", was)
    if not gone: c.act(app.id, ("click", "Cancel"))
    before = len(app.rows()); ok, out, ms = c.act(app.id, ("click", "Attach…")); opened = heard(before, "pressed", 2); seen = session.until(lambda: "File name" in c.look(app.id)[1], 6)
    closed = short(c.act(app.id, ("click", "Cancel"))[1]) if seen else short(out); row = heard(before, "attached", 4)
    say(when, "4 the system's file window", f"the call came back after {ms} ms; {'read' if seen else 'NOT in a look for 6 s'}; {'closed, the app heard it' if row else 'not closed: ' + closed}", was)
try:
    fill("old text"); phase("as usual", 0); fill("old text"); time.sleep(1.5); print("BEFORE", now(), flush=True)
    if KIND == "lock": session.lock(); so = session.holds(5)
    else: print("CUT", session.wts.WTSDisconnectSession(None, 0xFFFFFFFF, False), ctypes.get_last_error(), flush=True); time.sleep(3); so = connection() == 4
    print(f"STATE {KIND}: {so}, {now()}", flush=True)
    if so: phase(KIND, 1)
    else: print(f"CAN'T: this machine doesn't stay so ({KIND})", flush=True)
finally:
    print(f"\nEND {now()}\n\n### {NAME}, {KIND}\n\n| | as usual | {KIND} |\n|---|---|---|")
    for name, row in table.items(): print(f"| {name} | {row.get('as usual', '')} | {row.get(KIND, '')} |")
    app.close(); mcp.stop()
