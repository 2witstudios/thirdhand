"""What is on the clipboard and an agent pastes into a page. A file goes to whoever runs the website, so the person is asked each time; a text isn't one.
What the page got is what counts.   paste.py chrome|edge"""
import ctypes, os, shutil, subprocess, sys, time
from web import Web, here
import mcp
from files import folder
os.environ["THIRDHAND_TRACE"] = "1"; SAID = here.OUT / "said.txt"; SAID.write_bytes(b"")
# Only in this trial: what thirdhand says of its way to the front goes into a file.
mcp.serve = lambda exe, *more: subprocess.Popen([exe, "serve", *more], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=open(SAID, "ab"))
if not here.CI: raise SystemExit("this changes what is on the clipboard. Run it in CI")
def put(how, what): subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard -{how} '{what}'"], check=True, timeout=30)
def from_explorer(at, name):
    """The person selects a file in a window of Explorer's and copies it there. Explorer does it, so what lies there is as they would have it. The names of its formats."""
    script = f"""$ErrorActionPreference = 'Stop'; $shell = New-Object -ComObject Shell.Application; explorer.exe '{at}'
for ($i = 0; $i -lt 100 -and -not $w; $i++) {{ Start-Sleep -Milliseconds 200; $w = $shell.Windows() | Where-Object {{ $_.Document.Folder.Self.Path -eq '{at}' }} | Select-Object -First 1 }}
$one = $w.Document.Folder.ParseName('{name}'); $w.Document.SelectItem($one, 29); Start-Sleep -Milliseconds 500; $w.Document.SelectedItems().Item(0).InvokeVerb('copy'); Start-Sleep 1
Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Clipboard]::GetDataObject().GetFormats($false) -join '|'; $w.Quit()"""
    done = subprocess.run(["powershell", "-NoProfile", "-STA", "-Command", script], capture_output=True, text=True, timeout=60)
    if done.returncode: raise RuntimeError(done.stderr[:600])
    return done.stdout.strip().split("|")
def spelling():
    """What Windows calls a format that two apps have named in two spellings."""
    u = ctypes.windll.user32; first, second = (u.RegisterClipboardFormatW(n) for n in ("Thirdhand Its Test", "thirdhand its test")); name = ctypes.create_unicode_buffer(99); u.GetClipboardFormatNameW(second, name, 99); return first == second, name.value
bad = []
def check(name, fine, said=""): print("ok  " if fine else "FAIL", name, "" if fine else said, flush=True); fine or bad.append(name)
class During(list):
    """Something happens while the question is open: the clipboard gets something else."""
    def __init__(self, does): self.does = does
    def append(self, one): super().append(one); len(self) == 1 and self.does()
w = Web("paste", **({} if sys.argv[1] == "chrome" else {"browser": "Microsoft/Edge/Application/msedge.exe"})); a, at = str(w.pid), folder().resolve()
def file(name, size): (at / name).write_bytes(b"x" * size); return str(at / name), f"{name} {size}"
def person_in_the_browser():
    """The browser is the app that the person is in. Only there does it get a key: one that is lent the front, by the step `front` too, loses nearly every one, so none is
    sent to it (`bar::loses`). Without that a page gets nothing after a yes either, and the rows after a no say nothing."""
    u, k, H = ctypes.windll.user32, ctypes.windll.kernel32, ctypes.c_void_p; u.GetForegroundWindow.restype = u.FindWindowExW.restype = H; h = None
    while h := u.FindWindowExW(None, H(h), "Chrome_WidgetWin_1", None):
        p = ctypes.c_ulong(); u.GetWindowThreadProcessId(H(h), ctypes.byref(p))
        if str(p.value) == a and u.IsWindowVisible(H(h)): break
    for _ in range(5):
        if u.GetForegroundWindow() == h: return True
        me, other = k.GetCurrentThreadId(), u.GetWindowThreadProcessId(H(u.GetForegroundWindow()), None); u.AttachThreadInput(me, other, True); u.SetForegroundWindow(H(h)); u.AttachThreadInput(me, other, False); time.sleep(.5)
    return u.GetForegroundWindow() == h
def pasted(c, says, asked=None):
    """What came of Ctrl+V in the page's field: whether it was done, what the person was asked, what the agent heard and what the page got."""
    if not (there := person_in_the_browser()): check("the browser is in front, or the next row says nothing", False, here.front_app())
    c.says, c.asked = says, [] if asked is None else asked; since = len(w.posts); began = time.time()
    with here.Watch() as front: ok, out, _ = c.act(a, ("click", "Notes"), ("press", "ctrl+v"))
    print("       in front (s, who):", [(round(t - began, 2), who) for t, who in front.moves], "; asked", len(c.asked), "times", *(f"\n       {q}" for q, _, _ in (c.asked if len(c.asked) > 1 else ())), flush=True); end = time.time() + 2
    while time.time() < end and not any(s["what"] == "pasted" for _, s in w.posts[since:]): time.sleep(.05)
    return ok, [q for q, _, _ in c.asked], out.split("Window now")[0], [s for _, s in w.posts[since:] if s["what"] == "pasted"]
try:
    c = mcp.start(full=True); c.look(a); path, told = file("full.txt", 11); put("LiteralPath", path); ok, asked, out, got = pasted(c, "no")
    check("at Full a copied file goes into the page", not asked and [s["files"] for s in got] == [[told]], (ok, asked, out, got))
    c = mcp.start(chat=True); c.caller = {"agent": "ag-1", "name": "Tests", "machine": "tests", "job": "turn-1", "layers": [{"who": "machine", "name": "tests", "level": "ask", "rules": []}],
        "kept": [{"id": "apps", "app": "*", "answer": "allow"}, {"id": "sites", "site": "*", "answer": "allow"}, {"id": "unclear", "what": "unclear", "answer": "allow"}]}
    c.says = "yes"; c.look(a); c.act(a, ("click", "Notes"))
    put("Value", "only words"); ok, asked, out, got = pasted(c, "no"); check("a copied text goes in, and nobody is asked", not asked and [(s["files"], s["text"]) for s in got] == [([], "only words")], (ok, asked, out, got))
    print("a format named in two spellings is the same one, and is called:", *spelling(), flush=True)
    _, told = file("explorer.txt", 14); put("Value", "before it"); names = from_explorer(at, "explorer.txt"); print("Explorer's formats:", names, flush=True); check("Explorer copied it", "Shell IDList Array" in names, names)
    # After that the browser didn't come forward once on Windows 11, for the step `front`: seven times of seven (run 52474774577). Whether ours asks wrongly, or nobody can.
    for n in range(6):
        if n == 3: print("       THE TEST'S OWN WAY brings it forward:", person_in_the_browser(), here.front_app(), flush=True); them = subprocess.Popen([sys.executable, str(here.HERE / "person.py")], stdout=subprocess.DEVNULL); time.sleep(1.5)
        size = SAID.stat().st_size; was = here.front_app(); did = " ".join(c.act(a, {"do": "front"})[1].split())[:160]
        print(f"       AFTER EXPLORER {n}{', and after the test brought it once and another app of theirs came' if n > 2 else ''}: in front before {was}, idle {here.idle():.1f} s; the step `front`: {did}; after {here.front_app()}", flush=True)
        print("".join(f"         | {l}\n" for l in SAID.read_bytes()[size:].decode(errors="replace").splitlines() if "the front" in l), end="", flush=True)
    them.kill()
    ok, asked, out, got = pasted(c, "no"); check("a file copied in Explorer is asked about, and after a no the page has 0 files", len(asked) == 1 and "a file" in asked[0] and not any(s["files"] for s in got) and not got, (ok, asked, out, got))
    ok, asked, out, got = pasted(c, "yes"); check("and after a yes it has that one", len(asked) == 1 and [s["files"] for s in got] == [[told]], (ok, asked, out, got))
    path, told = file("proof.txt", 12); put("LiteralPath", path); ok, asked, out, got = pasted(c, "no"); print("the question:", asked, flush=True)
    check("a copied file is asked about, and a no sends nothing", len(asked) == 1 and "a file" in asked[0] and not got, (ok, asked, out, got))
    ok, asked, out, got = pasted(c, "yes"); check("after a yes the page gets that file", len(asked) == 1 and [s["files"] for s in got] == [[told]], (ok, asked, out, got))
    ok, asked, out, got = pasted(c, "no"); check("that yes doesn't last: the next paste is asked about", len(asked) == 1 and not got, (ok, asked, out, got))
    other, _ = file("other.txt", 13); ok, asked, out, got = pasted(c, "yes", During(lambda: put("LiteralPath", other))); print("changed meanwhile, the agent hears:", out[:500], flush=True)
    check("another file copied while the question is open doesn't go in by that yes", asked and not any(s["files"] for s in got) or len(asked) > 1, (ok, asked, out, got))
    put("Value", "words first"); c.asked = []; ok, asked, out, got = pasted(c, "no"); check("a text goes in again after that", not asked and [s["text"] for s in got] == ["words first"], (ok, asked, out, got))
finally: mcp.stop(); w.close(); shutil.rmtree(at, ignore_errors=True)
print("bad:", bad); sys.exit(bool(bad))
