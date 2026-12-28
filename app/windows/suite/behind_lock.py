"""What a yes from the phone could rely on while the computer is locked: whether a look tells the truth right after the app changed something itself, whether what was
told as done was done by the app's own word, and what becomes of a dialog that opens there. Nothing unlocks it, so what is there afterwards isn't seen here.

  behind_lock.py APP KIND     APP as in locked.py; KIND lock (LockWorkStation) or cut (the session is disconnected, as when a remote connection breaks)
"""
import collections, ctypes, os, pathlib, re, sys, time
import here, mcp, session
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
(NAME, _, HOW), KIND, ROUNDS = sys.argv[1].partition("-"), sys.argv[2], int(sys.argv[3]) if len(sys.argv) > 3 else 4
def policy():
    """The browsers' own, as an administrator could set it: windows aren't looked at for being covered. Only on this hosted machine."""
    import winreg
    for path in (r"SOFTWARE\Policies\Google\Chrome", r"SOFTWARE\Policies\Microsoft\Edge"):
        with winreg.CreateKeyEx(winreg.HKEY_LOCAL_MACHINE, path) as key: winreg.SetValueEx(key, "WindowOcclusionEnabled", 0, winreg.REG_DWORD, 0); print("SET", path, "key written, 100 ns since 1601:", winreg.QueryInfoKey(key)[2], flush=True)
if HOW == "seen": policy()
if NAME == "edge": up = here.chrome_up; here.chrome_up = lambda profile, url: up(profile, url, "Microsoft/Edge/Application/msedge.exe")
print("SIGNS IN BY ITSELF", session.signs_in_by_itself(off=True), flush=True); session.touched()
c = mcp.start(full=True); app = check.App("web" if NAME == "edge" else NAME); table = {}
short = lambda out: re.sub(r"\s+", " ", out.split("Window now")[0])[:300]
def connection():
    """WTSConnectState: 0 is active, 4 is disconnected."""
    p, n = ctypes.c_void_p(), ctypes.c_ulong(); ok = session.wts.WTSQuerySessionInformationW(None, 0xFFFFFFFF, 8, ctypes.byref(p), ctypes.byref(n)); return int.from_bytes(ctypes.string_at(p, 4), "little") if ok else "error"
def now(): return {"flag": session.flags(), "desktop": session.desktop(), "connection": connection(), "in front": session.front()[:40]}
def field(name):
    line = next((l for l in c.look(app.id)[1].splitlines() if f'field "{name}"' in l), None); m = line and re.search(r'= "(.*)"', line); return None if line is None else m[1] if m else ""
def heard(before, what, seconds=3):
    session.until(lambda: any(r["what"] == what for r in app.rows()[before:]), seconds); return next((r for r in app.rows()[before:] if r["what"] == what), None)
def disagree(so): return (so["flag"] == 0) != (so["desktop"] != "Default")
def proven(when, was, so):
    """By the flag AND by the input desktop, before and after. A cut session is known by its connection; what flag and desktop say there is a result, not a proof."""
    if (was["flag"], was["desktop"], was["connection"]) != (so["flag"], so["desktop"], so["connection"]): return False
    return {"as usual": so["flag"] == 1 and so["desktop"] == "Default" and so["connection"] == 0, "lock": so["flag"] == 0 and so["desktop"] == "error 5", "cut": so["connection"] == 4}[when]
def say(when, name, result, was, so=None):
    so = so or now(); ok = proven(when, was, so); cell = result if ok else f"DOESN'T COUNT, not proven {when}: {was} then {so}"
    table.setdefault(name, {}).setdefault(when, []).append(cell); print(f"ROW {when} | {name} | proven {ok}, flag and desktop {'DISAGREE' if disagree(so) else 'agree'} | {result} | before {was} | after {so}", flush=True); return ok
def told_of(out): return "done" if "confirmed:" in out and "NOT CONFIRMED" not in out else "failed" if "FAILED" in out or "REFUSED" in out else "not known" if "SENT" in out else "?" + short(out)[:60]
def outcome(told, did): return f"{'DONE' if did else 'NOT done'}, told {'as ' if told in ('done', 'failed') else ''}{told}"
def sign(when):
    """What UI Automation says of the page itself: could it tell that it isn't drawn any more?"""
    if NAME not in ("web", "edge"): return
    import subprocess
    r = subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient,UIAutomationTypes; $A=[Windows.Automation.AutomationElement]; $T=[Windows.Automation.TreeScope]; $w=$A::RootElement.FindAll($T::Children,(New-Object Windows.Automation.PropertyCondition($A::ProcessIdProperty,%s))); foreach($x in $w){ \"WINDOW '$($x.Current.Name)' offscreen $($x.Current.IsOffscreen) $($x.Current.BoundingRectangle)\"; foreach($d in $x.FindAll($T::Descendants,(New-Object Windows.Automation.PropertyCondition($A::ControlTypeProperty,[Windows.Automation.ControlType]::Document)))){ \"DOCUMENT '$($d.Current.Name)' offscreen $($d.Current.IsOffscreen) status '$($d.Current.ItemStatus)' $($d.Current.BoundingRectangle)\" } }" % int(app.id)], capture_output=True, text=True, errors="replace", timeout=60)
    print(f"SIGN {when}: {r.stdout.strip()} {r.stderr.strip()[:300]}", flush=True)
ON = [False]  # whether the box is ticked, by the app's own word
SAVED = {}  # what it saved last
def reads(key):
    """The line that a look taken now has for this control."""
    label = {"value": "Full name", "list": "Plan", "tick": "Newsletter"}[key]
    return next((l.strip() for l in c.look(app.id)[1].splitlines() if f'"{label}"' in l and not l.strip().startswith("text ")), "no such line")
def phase(when, n):
    print(f"\n== {when}: {now()}", flush=True); firsts, stale, counted = [], 0, 0
    # 1. The app changes its own line of status 0.7 or 0.8 s after a press, and writes down when. What does the first look after that say, and when is it true?
    for k in range(10):
        button, word, what = (("Clear after 700 ms", "Cleared", "cleared"), ("Check", "All is well", "answered"))[k % 2]
        was = now(); before = len(app.rows()); ok, out, _ = c.act(app.id, ("click", button)); row = heard(before, what)
        if not row: say(when, "1 a look after the app changed", f"round {k}: the app never did: {short(out)}", was); continue
        t = time.time(); looks = []
        while time.time() - t < 8:
            looks.append((round(time.time() - t, 2), word in c.look(app.id)[1]))
            if looks[-1][1]: break
        so = now(); print(f"  round {k}, {button}: looks begun at (s, true?) {looks[:12]}{' ...' if len(looks) > 12 else ''}", flush=True)
        if proven(when, was, so): counted += 1; stale += not looks[0][1]; firsts.append(looks[-1][0] if looks[-1][1] else "never in 8")
        else: say(when, "1 a look after the app changed", f"round {k}", was, so)
    table.setdefault("1 a look after the app changed", {}).setdefault(when, []).append(f"the first look still said the old value {stale} of {counted}; true in the look begun after, s: {firsts}"); print("FIRST LOOKS", when, table["1 a look after the app changed"][when][-1], flush=True)
    left = collections.Counter(); sign(when)
    # 2. What was told, against the app's own state, which it writes down as Save is pressed.
    for k in range(4 if when == "as usual" else ROUNDS):
        seen = {}
        i = 4 * n + k; name, plan, row, asked = f"Ida {i}", [p for p in ("Team", "Enterprise", "Free") if p != SAVED.get("plan")][i % 2], f"Parcel {1002 + i % 9}", []
        for key, do in (("value", ("type", "Full name", name)), ("list", ("choose", "Plan", plan)), ("tick", ("click", "Newsletter")), ("row", ("click", row))):
            was = now(); before = len(app.rows()); _, out, ms = c.act(app.id, do); so = now(); asked.append((key, told_of(out), was, so, short(out), ms)); w = now(); seen[key] = (w, reads(key), now()) if key != "row" else None; picked = heard(before, "selected", 1.5) if key == "row" else None
        was = now(); before = len(app.rows()); _, out, _ = c.act(app.id, ("click", "Save")); saved = heard(before, "saved"); say(when, "2 press", outcome(told_of(out), bool(saved)), was)
        if not saved: say(when, "2 the rest", "the app didn't save, so its state isn't known", was); continue
        its = saved["value"]; did = {"value": its["name"] == name, "list": its["plan"] == plan, "tick": bool(its["newsletter"]) != ON[0], "row": bool(picked)}; ON[0] = bool(its["newsletter"])
        for key, told, w, so, words, ms in asked: say(when, f"2 {key}", outcome(told, did[key]), w, so); print(f"    {ms} ms: {words}", flush=True)
        # A look right after the step, against what the app then saved. Only where the app's state had changed: otherwise old and new look the same.
        for key, field, true in (("value", "name", its["name"]), ("list", "plan", its["plan"]), ("tick", "newsletter", "on" if its["newsletter"] else "off")):
            if its[field] == SAVED.get(field): left[key] += 1; continue
            w, line, so = seen[key]; right = line.endswith(f'"Newsletter" {true}') or f'"Newsletter" {true} ' in line if key == "tick" else f'"{true}"' in line
            say(when, f"3 the first look after: {key}", "says what is true" if right else "says something OLD or else", w, so); print(f"    the app has {true!r}, the look: {line[:140]}", flush=True)
        SAVED.update(its)
    print("LEFT OUT", when, "the app's state hadn't changed:", dict(left), flush=True)
    was = now()
    # 4. A dialog of the app, and the system's own for a file.
    before = len(app.rows()); t = time.time(); ok, out, ms = c.act(app.id, ("click", "Rename…")); back = f"the call came back after {ms} ms ({'FAILED' if 'FAILED' in out else 'sent'})"; seen = session.until(lambda: '"New name"' in c.look(app.id)[1], 5)
    _, filled, _ = c.act(app.id, ("type", "New name", f"Nova {n}"), ("click", "Use this name")); row = heard(before, "renamed"); gone = session.until(lambda: '"New name"' not in c.look(app.id)[1], 5)
    say(when, "4 the app's dialog", f"{back}; {'read' if seen else 'NOT in a look for 5 s'}; {'filled in and closed, the app got ' + repr(row['value']) if row else 'NOT closed: ' + short(filled)}; {'gone' if gone else 'STILL in the look'}", was)
    if not gone: c.act(app.id, ("click", "Cancel"))
    was = now()
    before = len(app.rows()); ok, out, ms = c.act(app.id, ("click", "Attach…: No file chosen" if NAME in ("web", "edge") else "Attach…")); opened = heard(before, "pressed", 2); seen = session.until(lambda: "File name" in c.look(app.id)[1], 6)
    closed = short(c.act(app.id, ("click", "Cancel"))[1]) if seen else short(out); row = heard(before, "attached", 4)
    say(when, "4 the system's file window", f"the call came back after {ms} ms; {'read' if seen else 'NOT in a look for 6 s'}; {'closed, the app heard it' if row else 'not closed: ' + closed}", was)
try:
    phase("as usual", 0); HOW == "late" and policy(); time.sleep(1.5); print("BEFORE", now(), flush=True)
    if KIND == "lock": session.lock(); so = session.holds(5)
    else: print("CUT", session.wts.WTSDisconnectSession(None, 0xFFFFFFFF, False), ctypes.get_last_error(), flush=True); time.sleep(3); so = connection() == 4
    print(f"STATE {KIND}: {so}, {now()}", flush=True)
    if so: phase(KIND, 1)
    else: print(f"CAN'T: this machine doesn't stay so ({KIND})", flush=True)
finally:
    print(f"\nEND {now()}\n\n### {NAME}, {KIND}\n\n| | as usual | {KIND} |\n|---|---|---|")
    def cell(of): n = collections.Counter(of); return "<br>".join(f"{k} of {len(of)}: {w}" if len(of) > 1 else w for w, k in n.items())
    for name, row in table.items(): print(f"| {name} | {cell(row.get('as usual', []))} | {cell(row.get(KIND, []))} |")
    app.close(); mcp.stop()
