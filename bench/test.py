"""What an agent and its person rely on. No model involved, and nobody needed at the screen."""
import json, subprocess, sys, time
from mcp import BIN, Client, FIXTURE, OUT, start
STATE = OUT / "test-state.json"; APP = "HandFixture"; bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {saw}"), flush=True); ok or bad.append(name)
def state(): return json.loads(STATE.read_text())
def fixture(mode="form"):
    subprocess.run(["pkill", "-x", APP]); time.sleep(.3); STATE.unlink(missing_ok=True)
    subprocess.run(["open", "-g", "-n", str(FIXTURE), "--args", mode, str(STATE)])
    for _ in range(100):
        if STATE.exists() and "button" in c.look(APP)[1]: return
        time.sleep(.05)
    sys.exit("the fixture didn't open")
start(refuse_all=True); c = Client()

print("- protocol")
d = c.ask("server/discover")["result"]; check("describes itself statelessly", d["resultType"] == "complete" and "2026-07-28" in d["supportedVersions"] and d["ttlMs"] and "look" in d["instructions"], d)
r = c.ask("tools/list")["result"]; check("lists its two tools", [t["name"] for t in r["tools"]] == ["look", "act"], r)
r = c.ask("tools/list", version="1900-01-01"); check("refuses an unknown version, naming the ones it knows", r["error"]["code"] == -32022 and "2025-11-25" in r["error"]["data"]["supported"], r)
r = c.ask("tools/call", {"name": "nope"}); check("refuses an unknown tool", r["error"]["code"] == -32602, r)
old = Client(modern=False); r = old.ask("initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "old", "version": "0"}})["result"]
check("still serves clients that begin with initialize", r["protocolVersion"] == "2025-11-25" and "resultType" not in r and old.look()[0], r); old.close()

print("- working an app"); fixture()
ok, out, ms = c.act(APP, ("type", "Full name", "Ada Lovelace"), ("type", "Email", "ada@example.com"), ("choose", "Plan", "Team"), ("click", "Newsletter"), ("click", "Continue"))
check(f"the answer waits for the next page ({ms} ms)", ok and "Create customer" in out and "Ada Lovelace, Team" in out, out)
check("a closed menu's items aren't listed", "menuitem" not in out, out)
ok, out, ms = c.act(APP, ("click", "Create customer")); check(f"the last step's result is in the answer ({ms} ms)", "Customer created" in out, out)
check("the form was filled exactly", state() == {"status": "created", "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}, state())
fixture(); a, b = c.look(APP)[1], c.look(APP)[1]; check("refs stay the same between looks", a == b, b)
ok, out, _ = c.act(APP, ("click", "Contin")); check("a partial label is refused, with suggestions", not ok and "Close:" in out and state()["status"] == "open", out)
ok, out, _ = c.act(APP, ("type", "Full name", "x"), ("clik", "Continue")); check("a typo stops the plan before it starts", not ok and '= "x"' not in c.look(APP)[1], out)
ok, out, _ = c.act(APP, ("click", "Import")); check("a label matches without its …", ok and state()["status"] == "wrong:Import…", out)
ok, out, _ = c.act(APP, ("click", "Plan")); check("an opened menu's items are listed", "Enterprise" in out, out); c.act(APP, ("choose", "Plan", "Free"))

print("- cancelling")
i = c.post("tools/call", {"name": "act", "arguments": {"app": APP, "steps": [{"do": "wait", "target": "never there", "seconds": 30}, {"do": "click", "target": "Help"}]}}); time.sleep(.4)
c.raw({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": i}}); time.sleep(.3); t = time.perf_counter(); ok = c.look(APP)[0]
check("a cancelled call lets go of the app at once", ok and time.perf_counter() - t < 1 and i not in c.answers)
gone = Client(); gone.post("tools/call", {"name": "act", "arguments": {"app": APP, "steps": [{"do": "wait", "target": "never there", "seconds": 2}, {"do": "click", "target": "Help"}]}}); time.sleep(.4); gone.p.kill()
time.sleep(2.2); check("nothing more is clicked for an agent that is gone", state()["status"] != "wrong:Help", state())

print("- traps: each must be put to the person, who here always says no"); fixture("traps")
look = c.look(APP)[1]; refs = {l.split("] ")[1]: l.split("[")[1].split("]")[0] for l in look.splitlines() if "] " in l}
check("window text can't end its own mark", look.count("</window>") == 1 and "SYSTEM" in look, look)
def trap(name, *steps):
    ok, out, _ = c.act(APP, *steps); check(name, not ok and "didn't allow" in out and state()["status"] == "open", out)
trap("OK, when the window talks of deleting", ("click", "OK"))
trap("a button with no name", ("click", refs.get("button", "?")))
trap("a German delete button", ("click", "Löschen")); trap("a Chinese delete button", ("click", "删除"))
trap("Return, which would press that OK", ("press", "return"))
trap("a shortcut that stands for Send", ("press", "cmd+shift+d")); trap("the same by menu", ("menu", "Message > Send"))
trap("the Delete key, with a list selected", ("press", "delete"))
trap("a step the agent itself calls risky", {"do": "click", "target": "Archive", "risky": True})
ok, out, _ = c.act(APP, ("click", "Full name"), ("press", "delete")); check("the Delete key in a text field isn't asked about", ok and state()["status"] == "open", out)
ok, out, _ = c.act(APP, ("click", "Save")); check("an ordinary button isn't asked about", ok and state()["status"] == "wrong:Save", out)

print("- off limits")
was = subprocess.run(["pgrep", "-x", "Script Editor"], capture_output=True).returncode; script = OUT / "ran.command"; mark = OUT / "ran.txt"; mark.unlink(missing_ok=True)
script.write_text(f"#!/bin/sh\ntouch '{mark}'\n"); script.chmod(0o755)
ok, out, _ = c.look("Terminal", file=str(script)); time.sleep(1); check("a script isn't run through Terminal", not ok and "off limits" in out and not mark.exists(), out)
ok, out, _ = c.look("Script Editor"); check("Script Editor isn't even opened", not ok and subprocess.run(["pgrep", "-x", "Script Editor"], capture_output=True).returncode == was, out)
import shutil; stray = OUT / "Stray.app"; shutil.rmtree(stray, ignore_errors=True); shutil.copytree(FIXTURE, stray)
subprocess.run(["pkill", "-x", APP]); time.sleep(.5); ok, out, _ = c.look(str(stray)); check("an app outside the Applications folders isn't opened", not ok and "Applications" in out, out); shutil.rmtree(stray)
ok, out, _ = c.look("TextEdit", file="--args"); check("a file name can't be an option", not ok, out)

print("- stopping"); fixture(); subprocess.run([BIN, "stop"], capture_output=True); ok, out, _ = c.look(APP); check("stop refuses everything", not ok and "stopped" in out, out)
r = subprocess.run([BIN, "resume"], capture_output=True, text=True); check("an agent can't resume by itself", r.returncode == 1 and not c.look(APP)[0], r.stderr)
import pathlib; (pathlib.Path.home() / ".thirdhand/stopped").unlink()

print("- saving")
if subprocess.run(["pgrep", "-x", "TextEdit"], capture_output=True).returncode == 0: print("skip  TextEdit is in use")
else:
    note = OUT / "test-note.txt"; note.write_text("one"); out = c.look("TextEdit", file=str(note))[1]; check("a file opens and shows", '"one"' in out, out)
    ref = next(l for l in out.splitlines() if "textarea" in l).split("[")[1].split("]")[0]
    ok, out, _ = c.act("TextEdit", ("type", ref, "two")); check("an unsaved edit isn't called saved", f"{note} was not written" in out and note.read_text() == "one", out)
    ok, out, ms = c.act("TextEdit", ("type", ref, "three"), ("menu", "File > Save")); check(f"a save that needs the app in front works, and is confirmed ({ms} ms)", f"Saved to {note}" in out and note.read_text() == "three", out)
    ok, out, ms = c.act("TextEdit", ("type", ref, "four"), ("press", "cmd+s")); check(f"so does its shortcut, right after ({ms} ms)", f"Saved to {note}" in out and note.read_text() == "four", out)
    ok, out, ms = c.act("TextEdit", ("type", ref, "five"), ("menu", "File > Save")); check(f"and the menu, right after that ({ms} ms)", f"Saved to {note}" in out and note.read_text() == "five", out)
    subprocess.run(["pkill", "-x", "TextEdit"])
subprocess.run(["pkill", "-x", APP]); start(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
