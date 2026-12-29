"""Measuring: with two windows of the browser open, a question about the window for files names that one, and never the browser's other window or its website.
The other was opened later, so it is listed first. Every question gets a no, and is printed whole."""
import ctypes, pathlib, re, shutil, subprocess, sys, time; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import here, clicks, files; from clicks import t, u
from mcp import ANSWER, start, stop; from web import Web
bad = []; edge = "edge" in sys.argv; SECOND = "Mine"
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or bad.append(name)
def called(h): text = ctypes.create_unicode_buffer(200); u.GetWindowTextW(t.HWND(h), text, 200); return text.value
c = start(full=True); w = Web(**({"browser": "Microsoft/Edge/Application/msedge.exe"} if edge else {})); a = str(w.pid); port = w.server.server_port; them = long = None
def may(): c.caller = {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}], "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}, {"id": "unclear", "what": "unclear", "answer": "allow"}]}
def does(says, *steps):
    """Whether it was done, what the agent heard and what the person was asked, in the chat or, if it is too long for one, at the computer."""
    c.says = says; c.asked.clear(); ANSWER.write_text(says); ok, out, _ = c.act(a, *steps); there = ANSWER.read_text(encoding="utf8"); ANSWER.unlink(); return ok, out, [q for q, _, _ in c.asked] + [there] * (there != says)
try:
    beside = clicks.Beside(w); first = beside.windows()[0]; subprocess.run([here.ours[w.profile].args[0], f"--user-data-dir={w.profile}", "--new-window", f"http://localhost:{port}/mine"], timeout=20); end = time.time() + 15
    while not (new := [h for h in beside.windows() if h != first and SECOND in called(h)]) and time.time() < end: time.sleep(.05)
    second = new[0]; c = start(chat=True); may(); them, window = files.person(); time.sleep(11); check("the person is in their own app", files.theirs_in_front(window, (500, 350))); c.look(a)
    long = files.folder().resolve(); (long / "rowfile.txt").write_text("x" * 20)
    ok, out, _ = does("yes", ("click", "Screenshots: No file chosen"), ("wait", "File name:")); check("a file window opens", ok, out)
    does("yes", ("type", "File name:", str(long))); does("yes", ("click", "Open")); row, end = None, time.time() + 6
    while not row and time.time() < end: row = re.search(r'row "(rowfile[^"]*)"', c.look(a)[1]); time.sleep(.1)
    check("the folder's rows are told", bool(row), c.look(a)[1][:1500]); row = row[1]; does("yes", ("type", "File name:", str(long / "rowfile.txt"))); print("the website of the file field:", w.url, "  the other window's:", f"http://localhost:{port}/mine", flush=True)
    for name, step in (("open the row", ("open", row)), ("click the row", ("click", row)), ("Alt and O", ("press", "alt+o"))):
        # The window for files can bring its own browser window over the other.
        u.SetWindowPos(t.HWND(second), None, 0, 0, 0, 0, 0x13); time.sleep(.3); there = beside.windows(); print(f"\n{name}. The browser's windows, from the top: {[called(h) for h in there]}; as the agent is told them: {re.findall(r'^ ?(?:window|dialog) .*', c.look(a)[1], re.M)}", flush=True)
        check(f"{name}: both windows are open, the second first", there == [second, first], (there, second, first)); before = w.state["files"]; ok, out, read = does("no", step); time.sleep(.5)
        for q in read: print(f"asked  {len(q)} characters: {' '.join(q.split())}", flush=True)
        said = " ".join(" ".join(read).split()); check(f"{name}: asked once, and after a no nothing goes", len(read) == 1 and not ok and w.state["files"] == before, (read, out)); check(f"{name}: it names the window “Open”", "in the window “Open”" in said or "Window: Open" in said, said)
        check(f"{name}: it names neither the browser's other window nor its website", SECOND not in said and "localhost" not in said, said); check(f"{name}: it names the website of the file field", f"127.0.0.1:{port}" in said, said)
finally: long and shutil.rmtree(long, ignore_errors=True); them and them.kill(); w.close(); stop()
print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
