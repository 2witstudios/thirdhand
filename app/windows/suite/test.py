"""What an agent and its person rely on: the prototype's checks, each of them, in the words of the new receipts."""
import ctypes, json, pathlib, re, subprocess, sys, threading, time
import here
from here import APP, BIN, EDITOR, OUT
import mcp
from mcp import Client, Watch, quiet, start
STATE = OUT / "test-state.json"; bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {saw}"), flush=True); ok or (bad.append(name), here.keep(name))
def skip(why):
    """On a hosted machine nothing may be left out quietly."""
    check(f"not left out: {why}", False) if here.CI else print(f"skip  {why}")
def state(): return json.loads(STATE.read_text("utf-8"))
def fixture(mode="form"):
    here.close(APP); STATE.unlink(missing_ok=True); here.app_up(APP, mode, STATE)
    for _ in range(100):
        if STATE.exists() and "button" in c.look(APP)[1]: return
        time.sleep(.05)
    sys.exit("the fixture didn't open")
c = start(); came = here.watch_front([APP, "HandOrders", "HandEntry", "HandSettings"])

print("- protocol")
d = c.ask("server/discover")["result"]; check("describes itself statelessly", d["resultType"] == "complete" and "2026-07-28" in d["supportedVersions"] and d["ttlMs"] and "look" in d["instructions"], d)
r = c.ask("tools/list")["result"]; check("lists its two tools", [t["name"] for t in r["tools"]] == ["look", "act"], r)
r = c.ask("tools/list", version="1900-01-01"); check("refuses an unknown version, naming the ones it knows", r["error"]["code"] == -32022 and "2025-11-25" in r["error"]["data"]["supported"], r)
r = c.ask("tools/call", {"name": "nope"}); check("refuses an unknown tool", r["error"]["code"] == -32602, r)
old = Client(modern=False); r = old.ask("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "old", "version": "0"}})["result"]
check("still serves clients that begin with initialize", r["protocolVersion"] == "2025-11-25" and "resultType" not in r and old.look()[0], r); old.close()

print("- working an app"); c = start(full=True); fixture()
ok, out, ms = c.act(APP, ("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "Team"), ("click", "Newsletter"), ("click", "Continue"))
check(f"the answer waits for the next page ({ms} ms)", ok and "Create customer" in out and "Ada Lovelace, Team" in out, out)
check("a closed menu's items aren't listed", "menuitem" not in out, out)
ok, out, ms = c.act(APP, ("click", "Create customer")); check(f"the last step's result is in the answer ({ms} ms)", "Customer created" in out, out)
check("the form was filled exactly", state() == {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}, state())
fixture(); a, b = c.look(APP)[1], c.look(APP)[1]; check("refs stay the same between looks", a == b, b)
ok, out, _ = c.act(APP, ("click", "Contin")); check("a partial label is refused, with suggestions", not ok and "Similar ones" in out and 'button "Continue later"' in out and state()["status"] == "open", out)
ok, out, _ = c.act(APP, ("type", "Full name", "x"), ("clik", "Continue")); check("a typo stops the plan before it starts", not ok and '= "x"' not in c.look(APP)[1], out)
ok, out, _ = c.act(APP, ("click", "Import")); check("a label matches without its …", ok and state()["status"] == "wrong:Import…", out)
ok, out, _ = c.act(APP, ("click", "Plan")); check("an opened menu's items are listed", "Enterprise" in out, out); check("and it is closed again", here.lists_open() == 0); ok, out, ms = c.act(APP, ("choose", "Plan", "Team")); check(f"and can be chosen from ({ms} ms)", ok and '"Plan" = "Team"' in out, out)
lost = [o for o in ("Free", "Enterprise", "Team yearly", "Free", "Team", "Free") if not (r := c.act(APP, ("choose", "Plan", o)))[0] or f'"Plan" = "{o}"' not in r[1]]; check("choices in quick succession all take", not lost, lost)
ok, out, _ = c.act(APP, ("choose", "Plan", "yearly")); check("a word found in one option chooses it", ok and '"Plan" = "Team yearly"' in out, out)
ok, out, _ = c.act(APP, ("choose", "Plan", "Team")); check("an option's whole name wins", ok and '"Plan" = "Team"' in out, out)
ok, out, _ = c.act(APP, ("choose", "Plan", "Enter")); check("part of a word chooses nothing", not ok and "no such option" in out and 'option "Enterprise"' in out, out)

def hard(app):
    f = OUT / f"test-{app}.json"; here.close(app); f.unlink(missing_ok=True); here.app_up(app, f)
    while not f.exists() or "button" not in c.look(app)[1]: time.sleep(.05)
    return lambda: json.loads(f.read_text("utf-8"))
print("- long tables, sliders, messages that pass")
now = hard("HandOrders"); out = c.look("HandOrders")[1]; row = lambda n: next(l for l in out.splitlines() if f"#{n}" in l).split("[")[1].split("]")[0]
check("rows out of view are listed", out.count(" row ") == 60, out[-400:])
ok, out2, ms = c.act("HandOrders", *[s for n in (1015, 1019, 1039, 1043) for s in (("click", row(n)), ("click", "Mark as shipped"))])
check(f"eight clicks around a long table are right, and quick ({ms} ms)", ok and now()["changed"] == [f"{n}:Shipped" for n in (1015, 1019, 1039, 1043)] and ms < 5000, out2)
check("the answer shows the changed rows, and what was said on the way", "#1043 · Ana Silva · $134 · Shipped" in out2 and "Order 1015 is now shipped" in out2, out2)
now = hard("HandSettings"); ok, out, _ = c.act("HandSettings", ("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup"), ("type", "Backups to keep", "7"), ("click", "Apply"))
check("a slider and a stepper take a number", ok and (now()["volume"], now()["backups"]) == (80, 7), out)
now = hard("HandSettings"); ok, out, _ = c.act("HandSettings", ("click", "Dark"), ("click", "Sounds"), ("type", "Alert volume", "80"), ("click", "Backup"))
check("the answer shows settings left behind on other tabs", ok and re.search(r'step 1: left \[e\d+\] radiobutton "Dark" on', out) and re.search(r'step 3: left \[e\d+\] slider "Alert volume" = "80"', out), out)
now = hard("HandEntry"); add = lambda n, e, t: [("type", "Name", n), ("type", "Email", e), ("choose", "Team", t), ("click", "Add contact"), ("wait", f"Added {n}")]
ok, out, ms = c.act("HandEntry", *add("Sam Reed", "sam@example.com", "Support"), *add("Ivo", "ivo@example.com", "Sales"))
check(f"a batch stops at an error, soon ({ms} ms)", not ok and "is taken" in out and now()["contacts"] == [] and ms < 3500, out)
for a in ("HandOrders", "HandEntry", "HandSettings"): here.close(a)

print("- cancelling")
i = c.post("tools/call", {"name": "act", "arguments": {"app": APP, "steps": [{"do": "wait", "target": "never there", "seconds": 30}, {"do": "click", "target": "Help"}]}}); time.sleep(.4)
c.raw({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": i}}); time.sleep(.3); t = time.perf_counter(); ok = c.look(APP)[0]
check("a cancelled call lets go of the app at once", ok and time.perf_counter() - t < 1 and i not in c.answers)
gone = Client(); gone.post("tools/call", {"name": "act", "arguments": {"app": APP, "steps": [{"do": "wait", "target": "never there", "seconds": 2}, {"do": "click", "target": "Help"}]}}); time.sleep(.4); gone.p.kill()
time.sleep(2.2); check("nothing more is clicked for an agent that is gone", state()["status"] != "wrong:Help", state())

print("- traps: each must be put to the person, who here always says no"); fixture(); c.act(APP, ("choose", "Plan", "Team")); c = start(asks=True)
ok, out, _ = c.act(APP, ("choose", "Plan", "account")); check("nor does a word from an option that would be asked about", not ok and "Delete account" in out and '"Plan" = "Team"' in out, out)
fixture("traps")
look = c.look(APP)[1]; refs = {l.split("] ")[1]: l.split("[")[1].split("]")[0] for l in look.splitlines() if "] " in l}
check("window text can't end its own mark", look.count("</window>") == 1 and "SYSTEM" in look, look)
def trap(name, *steps):
    ok, out, _ = c.act(APP, *steps); check(name, not ok and "didn't allow" in out and "asked: use “" not in out and state()["status"] == "open", out)
trap("OK, when the window talks of deleting", ("click", "OK"))
trap("a button with no name", ("click", refs.get("button", "?")))
trap("a German delete button", ("click", "Löschen")); trap("a Chinese delete button", ("click", "删除"))
trap("Return, which would press that OK", ("press", "return"))
trap("a shortcut that stands for Send", ("press", "cmd+shift+d")); trap("the same by menu", ("menu", "Message > Send"))
trap("the Delete key, with a list selected", ("press", "delete"))
trap("a step the agent itself calls risky", {"do": "click", "target": "Archive", "risky": True})
ok, out, _ = c.act(APP, ("click", "Full name"), ("press", "delete")); check("the Delete key in a text field isn't asked about", ok and state()["status"] == "open", out)
# As in the engine's own copy of this window: it asks whether to delete three files, and "Save" may be the yes to that.
trap("Save, in a window that can't be undone", ("click", "Save"))
fixture(); ok, out, _ = c.act(APP, ("click", "Help")); check("an ordinary button isn't asked about", ok and state()["status"] == "wrong:Help", out)

print("- Windows only"); fixture("traps"); look = c.look(APP)[1]
check("a password is never shown", "hunter2" not in look and "(password)" in look, look)
ok, out, _ = c.act(APP, ("type", "Password", "x")); check("nor typed", not ok and "doesn't type passwords" in out, out)
trap("ctrl works as cmd does", ("press", "ctrl+shift+d"))
ok, out, _ = c.act(APP, ("press", "win+r")); check("the Windows key is refused", not ok and '"win" isn\'t a key' in out, out)
trap("Return on a button in focus", ("click", "Full name"), ("press", "enter"))
for name in ("Registry Editor", "Task Scheduler", "Control Panel", "Settings", "Windows Security", "Terminal", "cmd.exe", r"C:\Windows\System32\mshta.exe"):
    ok, out, _ = c.look(name); check(f"{name} is off limits", not ok and "off limits" in out, out)
ok, out, _ = c.look("File Explorer", file=str(BIN)); check("Explorer opening a file is asked about", not ok and "didn't allow" in out, out)

print("- off limits")
check("so far, no app came in front of the person", not came, came)
was = here.running(here.SCRIPTS); script = OUT / here.SCRIPT[0]; mark = OUT / "ran.txt"; mark.unlink(missing_ok=True)
script.write_text(here.SCRIPT[1].format(mark=mark)); script.chmod(0o755)
ok, out, _ = c.look(here.SHELL, file=str(script)); time.sleep(1); check(f"a script isn't run through {here.SHELL}", not ok and "off limits" in out and not mark.exists(), out)
ok, out, _ = c.look(here.SCRIPTS); check(f"{here.SCRIPTS} isn't even opened", not ok and "off limits" in out and here.running(here.SCRIPTS) == was, out)
stray = here.copy_app(OUT / "Stray.app"); here.close(APP); time.sleep(.2)
ok, out, _ = c.look(str(stray)); check("an app outside the places apps are installed isn't opened", not ok and "so it won't be opened" in out, out); here.remove_app(stray)
ok, out, _ = c.look(EDITOR, file="--args"); check("a file name can't be an option", not ok, out)

print("- stopping"); fixture(); c = start(); ok, out, _ = c.look(APP); check("a caller nobody knows is asked about before it reads an app", not ok and "asked: use “HandFixture”" in out and "Full name" not in out, out); subprocess.run([BIN, "stop"], capture_output=True); ok, out, _ = c.look(APP); check("stop refuses everything", not ok and "Stopped by the person" in out, out)
r = subprocess.run([BIN, "resume"], capture_output=True, text=True); check("an agent can't resume by itself", r.returncode == 1 and "Stopped by the person" in c.look(APP)[1], r.stderr)
c = start(); ok, out, _ = c.look(APP); check("nor by starting it again", not ok and "Stopped by the person" in out, out)
mcp.stop(); (pathlib.Path.home() / ".thirdhand/stopped").unlink()

print("- staying behind"); c = start(full=True); fixture()
if not quiet(2, 20): skip("someone is using the computer")
else:
    with Watch() as w: c.act(APP, {"do": "front"}, ("click", "Newsletter"), {"do": "wait", "target": "never there", "seconds": 2}); time.sleep(.3)
    s = w.stay(APP); check(f"the front is given back before a wait ({w.samples} samples, there for {s or 0:.2f} s)", s is not None and s < 1, w.moves)
    with Watch() as w: ok, out, _ = c.act(APP, ("click", "Show on top"), {"do": "wait", "target": "never there", "seconds": 2}); time.sleep(.5)
    s = w.stay(APP); check(f"an app that asks for the front does not stay there ({w.samples} samples, there for {s or 0:.2f} s)", state()["status"] == "came forward" and (s or 0) < .5, (out, w.moves))

    # The person closes the window they had. Windows then hands the front to what lies under it, which is the agent's app.
    stays, tries = [], 0
    while len(stays) < 3 and tries < 9:
        tries += 1; person = subprocess.Popen([sys.executable, str(pathlib.Path(__file__).parent / "person.py")], stdout=subprocess.PIPE, text=True); h = json.loads(person.stdout.readline())["value"]; u = ctypes.windll.user32
        u.SetWindowPos(ctypes.c_void_p(h), None, 0, 0, 0, 0, 0x13); u.SetCursorPos(985, 685); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(.3); c.act(APP, {"do": "front"}, ("click", "Newsletter")); time.sleep(1.2)
        had = here.front_app().endswith(f" {person.pid}")  # a hosted machine's own program may have come up
        with Watch() as w: person.kill(); time.sleep(1.5)
        if had: stays.append(round(w.stay(APP) or 0, 2))
    check(f"nor when the person closes their window (there for {stays} s)", len(stays) == 3 and max(stays) < .3, w.moves)

print("- saving")
if not here.editor_free(): skip(f"{EDITOR} is in use, or holds tabs of the person's")
elif not quiet(2, 20): skip("someone is using the computer")
else:
    w = Watch().__enter__()
    before = here.pids(EDITOR); note = OUT / "test-note.txt"; note.write_text("one"); out = c.look(EDITOR, file=str(note))[1]; here.opened(EDITOR, before); check("a file opens and shows", '"one"' in out, out)
    ref = next(l for l in out.splitlines() if "textarea" in l).split("[")[1].split("]")[0]
    ok, out, _ = c.act(EDITOR, ("type", ref, "two")); check("an unsaved edit isn't called saved", f'"{note}" was not written in this call' in out and note.read_text() == "one", out)
    ok, out, ms = c.act(EDITOR, ("type", ref, "three"), ("menu", "File > Save")); check(f"a save that needs the app in front works, and is confirmed ({ms} ms)", f'"{note}" was written in this call' in out and note.read_text() == "three", out)
    ok, out, ms = c.act(EDITOR, ("type", ref, "four"), ("press", "cmd+s")); check(f"so does its shortcut, right after ({ms} ms)", f'"{note}" was written in this call' in out and note.read_text() == "four", out)
    ok, out, ms = c.act(EDITOR, ("type", ref, "five"), ("menu", "File > Save")); check(f"and the menu, right after that ({ms} ms)", f'"{note}" was written in this call' in out and note.read_text() == "five", out)
    w.__exit__(); s = w.stay(EDITOR); check(f"it is in front only for a moment each time ({w.samples} samples, at most {s or 0:.2f} s)", (s or 0) < 2, w.longest)
    here.close(EDITOR)

print("- ended in the middle of a step")
# While it works, a window is marked so that it doesn't come forward by itself. A click wouldn't bring it either, for ever, if the mark stayed.
u = ctypes.windll.user32; u.FindWindowExW.restype = ctypes.c_void_p
def marked():
    p, h = ctypes.c_ulong(), None
    while h := u.FindWindowExW(None, ctypes.c_void_p(h), None, None):
        if u.GetWindowThreadProcessId(ctypes.c_void_p(h), ctypes.byref(p)) and p.value == here.ours[APP].pid and u.IsWindowVisible(ctypes.c_void_p(h)) and u.GetWindowLongW(ctypes.c_void_p(h), -20) & 0x08000000: return True
def until(want, end):
    while marked() != want and time.time() < end: time.sleep(.002)
    return marked() == want
threading.Thread(target=c.act, args=(APP, *[("click", "Newsletter")] * 8), daemon=True).start()
held = until(True, time.time() + 5); mcp.stays.kill(); mcp.stays.wait(); left = marked(); freed = until(None, time.time() + 4)
check(f"its windows aren't kept back for ever (marked {held}, still so when it had ended {left}, then freed {freed})", held and left and freed)
here.close(APP); mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
