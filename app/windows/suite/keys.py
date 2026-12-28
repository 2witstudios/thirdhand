"""The person writes in one window of a browser, and the agent works in another of the same one. A key of the agent's never goes into
their text, by itself as little as after other steps, and does go to the agent's page. Takes the front and the keyboard."""
import ctypes, os, pathlib, re, subprocess, sys, time; sys.path.append(str(pathlib.Path(__file__).parent / "web"))
import clicks, here, mcp
from ctypes import wintypes as t
from mcp import start
from web import Web
if not ("CI" in os.environ or "--nobody-here" in sys.argv): sys.exit("this takes the front and the keyboard. Run it in CI, or with --nobody-here")
NO = ("the app's cursor isn't known to be in the window you work in", "The person was in that window last."); bad = []
def says(name, good, saw): print("ok  " if good else "FAIL", name, *([] if good else [saw]), flush=True); good or bad.append(name); return good
def title(window): name = ctypes.create_unicode_buffer(200); clicks.u.GetWindowTextW(t.HWND(window), name, 200); return name.value
c = start(full=True); w = Web(); a = str(w.pid); them = clicks.Beside(w, w.url + "mine")
def refused(name, version, window=None, starts="Mine"):
    """Their text is whole, the agent's field is as it was, and the answer says why."""
    window = window or them.window; before = title(window); ok, out, ms = c.act(a, ("press", "backspace")); time.sleep(.7); after = title(window)
    says(f"{name} ({ms} ms)", after == before and before.startswith(starts) and any(n in out for n in NO) and w.state["version"] == version, (before, after, w.state["version"], out[:600]))
def tap(*keys):
    for k in keys: clicks.u.keybd_event(k, 0, 0, 0); time.sleep(.03)
    for k in keys[::-1]: clicks.u.keybd_event(k, 0, 2, 0); time.sleep(.03)
def theirs_in_a_tab():
    """Their text in another tab of the only window. Gives that window."""
    window = clicks.Beside(w).windows()[0]; subprocess.run([here.ours[w.profile].args[0], f"--user-data-dir={w.profile}", w.url + "mine"], timeout=20); shown(window, "Mine"); time.sleep(1); return window
def shown(window, starts):
    end = time.time() + 10
    while not title(window).startswith(starts) and time.time() < end: time.sleep(.05)
    title(window).startswith(starts) or says(f"the tab {starts}", False, title(window))
def writes(): clicks.click(600, 520); time.sleep(.6); front = clicks.u.GetForegroundWindow(); front == them.window or says("their window is in front", False, front)
try:
    c.look(a); them.on = False
    with them:
        writes(); refused("they write, and the agent has used nothing yet: no key", "")
        ok, out, _ = c.act(a, ("type", "Version", "mine")); says("the agent has written in its page", w.state["version"] == "mine", out[:600])
        writes(); refused("they write, and the agent has its page: no key", "mine")
        over = clicks.Person(); time.sleep(.5); front = over.front(); time.sleep(2.5); ok, out, _ = c.act(a, ("type", "Version", "other"))
        # The same word again would change nothing, and isn't a use.
        says("the agent writes in its page once more", w.state["version"] == "other", (w.state["version"], out[:600])); before = title(them.window)
        ok, out, ms = c.act(a, ("press", "backspace")); time.sleep(.7)
        says(f"they are in another app, and the agent has its page: the key is sent, and not into their text ({ms} ms)", not any(n in out for n in NO) and title(them.window) == before, (before, title(them.window), out[:600]))
        says("that app stays in front", front and clicks.u.GetForegroundWindow() == over.window, front); over.p.kill()
        # A known gap, older than this test: once they have been in another window of that Chrome, the key gets nowhere, and the answer says that
        # it isn't confirmed. It belongs to the shared Chrome.
        print("off  the key arrives in the agent's page:", w.state["version"] == "othe", "said to be confirmed:", "1 confirmed" in out, flush=True)
finally: w.close()
w = Web(); a = str(w.pid)
try:
    c.look(a); ok, out, _ = c.act(a, ("type", "Version", "mine")); says("the agent has written in its tab", w.state["version"] == "mine", out[:600])
    window = theirs_in_a_tab(); r = clicks.t.RECT(); clicks.u.GetWindowRect(clicks.t.HWND(window), ctypes.byref(r)); clicks.bring(w.pid); clicks.click((r.left + r.right) // 2, r.top + (r.bottom - r.top) * 3 // 4); time.sleep(.3)
    tap(0x23); tap(ord("X")); shown(window, "their words"); time.sleep(.3); refused("they went to another tab of the agent's window, and write there: no key", "mine", window, "their words")
finally: w.close()
w = Web(); a = str(w.pid)
try:
    # Their text is there before the agent comes, and lies beneath its tab.
    window = theirs_in_a_tab(); clicks.bring(w.pid); tap(0x11, ord("1")); shown(window, "Hand Store"); time.sleep(3); c.look(a)
    ok, out, _ = c.act(a, ("type", "Version", "mine")); says("the agent has written in the tab over theirs", w.state["version"] == "mine", out[:600])
    ok, out, _ = c.act(a, ("press", "ctrl+w")); shown(window, "Mine"); print("      ", out.splitlines()[:2], flush=True)
    refused("the agent closed its tab, and theirs lay beneath: no key", "mine", window)
finally: w.close()
w = Web(); a = str(w.pid)
try:
    window = theirs_in_a_tab(); clicks.bring(w.pid); tap(0x11, ord("1")); shown(window, "Hand Store"); time.sleep(3); c.look(a)
    ok, out, _ = c.act(a, ("type", "Version", "mine")); says("the agent has written in the tab over theirs again", w.state["version"] == "mine", out[:600])
    # The tab's own button, and not the window's: it stands right below its tab.
    ok, seen, *_ = c.look(a); after = seen[seen.find('tab "Hand Store'):]; close = re.search(r'\[(e\d+)\] button "Close', after)
    if says("the tab has a button that closes it", bool(close), after[:900]) and (ok := c.act(a, ("click", close[1])))[0] is not None: print("      ", ok[1].splitlines()[:2], flush=True)
    shown(window, "Mine"); refused("the agent closed its tab with a click, and theirs lay beneath: no key", "mine", window)
finally: w.close()
# A Store app's window belongs to another process than the app: what the person does in it is told by the app all the same. The
# server has a calculator of the older kind. Escape, which clears it: a digit is never typed where no field has the cursor.
before = here.pids("Calculator"); here.system_up("Calculator"); find = clicks.u.FindWindowW; find.restype = t.HWND; end = time.time() + 15
while not (calc := find("ApplicationFrameWindow", "Calculator")) and time.time() < end: time.sleep(.1)
if calc and not before:
    here.ours["Calculator?"] = here.pids("Calculator"); time.sleep(2); a = "Calculator"; c.look(a); ok, out, _ = c.act(a, ("click", "One")); r = t.RECT()
    clicks.u.SetForegroundWindow(t.HWND(calc)); time.sleep(.5); clicks.u.GetWindowRect(t.HWND(calc), ctypes.byref(r)); clicks.click((r.left + r.right) // 2, r.top + 16); time.sleep(.3); tap(ord("7")); time.sleep(.5)
    ok, no, _ = c.act(a, ("press", "escape")); shows = c.look(a)[1]; says("they typed in a Store app: no key", NO[1] in no and "17" in shows, (out[:300], no[:300], shows[:600]))
    time.sleep(2.5); ok, out, _ = c.act(a, ("click", "Two"), ("press", "escape")); shows = c.look(a)[1]; says("the agent clicks there again, and its key goes", not any(n in out for n in NO) and "Display is 0" in shows, (out[:400], shows[:600]))
    here.close("Calculator")
else: print("off  no Store calculator here", flush=True)
mcp.stop(); mcp.not_confirmed(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
