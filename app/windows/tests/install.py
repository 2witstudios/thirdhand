"""install.py <zip> <version> [<zip of 0.3.2>]: what a release has for this PC is put there by install.ps1 as people run it, exchanged for
a newer one while an agent uses it, and left as it is if a download is broken. With the third, that one is ended and replaced, however
often agents start it again. With "late" behind that it ends after the first of these. It installs, so it runs on hosted machines alone."""
import base64, ctypes, functools, hashlib, http.server, json, os, pathlib, shutil, subprocess, sys, tempfile, threading, time, zipfile

if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("It installs Third Hand, so only on a hosted machine.")
given, version = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
own = pathlib.Path(__file__).parent; home = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/thirdhand"
there = pathlib.Path(tempfile.mkdtemp()); BAD = []
class Releases(http.server.SimpleHTTPRequestHandler):
    """As GitHub: `latest` leads to the release's page, and its files lie below its tag."""
    def log_message(self, *a): pass
    def do_GET(self):
        if self.path == "/latest": self.send_response(302); self.send_header("Location", f"/tag/v{version}"); self.end_headers(); return
        self.path = self.path.replace(f"/download/v{version}/", "/"); super().do_GET()
web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Releases, directory=str(there)))
threading.Thread(target=web.serve_forever, daemon=True).start()
# The script as it is released, but for where it downloads from.
script = (own.parent / "install.ps1").read_text(encoding="utf8"); real = "'https://github.com/2witstudios/thirdhand/releases'"
assert script.count(real) == 1
(there / "install.ps1").write_text(script.replace(real, f"'http://127.0.0.1:{web.server_port}'"), encoding="utf8")


def check(what, ok, more=""):
    print("ok  " if ok else "FAIL", what, "" if ok else more, flush=True)
    if not ok: BAD.append(what)
def sums(of=None): (there / "SHA256SUMS").write_bytes(f"{of or hashlib.sha256((there / given.name).read_bytes()).hexdigest()}  {given.name}\n".encode())
# As on a Windows that nobody has changed: no script file may run. And without the modules of the PowerShell that started this.
ENV = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}
def install(shell):
    line = f"Get-ExecutionPolicy; irm http://127.0.0.1:{web.server_port}/install.ps1 | iex"
    # Python itself would go on waiting if something that was started here held what is read. Then this says so.
    late = threading.Timer(180, lambda: (print(f"FAIL {shell} ends once it is done, and what it says ends too", flush=True), os._exit(1))); late.start()
    out = subprocess.run([shell, "-NoProfile", "-ExecutionPolicy", "Restricted", "-Command", line], capture_output=True, text=True, env=ENV); late.cancel()
    check(f"{shell} lets no script file run", out.stdout.startswith("Restricted"), out.stdout[:80])
    print("     ", " ".join((out.stdout + out.stderr).split())[:600], flush=True); return out
def has(): return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in home.glob("*")} if home.exists() else {}
def agent():
    a = subprocess.Popen([home / "thirdhand.exe", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE); threading.Timer(300, a.kill).start(); return a
def says(a, n):
    hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "try", "version": "0"}}
    a.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": "initialize", "params": hello}).encode() + b"\n"); a.stdin.flush()
    said = json.loads(a.stdout.readline() or b"{}"); return said.get("result", {}).get("serverInfo", {}).get("version") or f"{said}"


check("nothing is there before", not has(), has())
shutil.copy(given, there / given.name); sums("0" * 64)
out = install("powershell"); check("a broken download changes nothing, and says so", "broken" in out.stdout + out.stderr and not has(), has())
sums(); out = install("powershell"); first = has()
check("it says which version", f"Third Hand {version} is in" in out.stdout, out.stdout)
check("it is installed", set(first) == {"thirdhand.exe", "app-store.exe", "LICENSE"} and f"{home}" in out.stdout, first)
told = subprocess.run([home / "app-store.exe"], capture_output=True, text=True, timeout=20); check("app-store.exe starts", "app-store" in told.stdout + told.stderr)
one = agent(); check("an agent is answered, by this version", says(one, 1) == version)

# A newer one: the same programs with a byte more at their ends, which Windows doesn't mind.
with zipfile.ZipFile(given) as old, zipfile.ZipFile(there / "next.zip", "w", zipfile.ZIP_DEFLATED) as new:
    for name in old.namelist(): new.writestr(name, old.read(name) + (b"\0" if name.endswith(".exe") else b""))
os.replace(there / "next.zip", there / given.name)
out = install("pwsh"); second = has()
check("a broken download leaves the one that is there", second == first and "broken" in out.stdout + out.stderr, second)
# Python holds the second program so that Windows gives it no other name, once the first is exchanged already.
sums()
with open(home / "app-store.exe", "rb"): out = install("powershell")
check("if one can't be exchanged, both stay as they were", has() == first and out.stderr.strip() != "", has())
def serving():
    find = "Get-CimInstance Win32_Process -Filter \"Name like 'thirdhand%'\" | Where-Object CommandLine -match ' serve' | ForEach-Object { \"$($_.ProcessId) $($_.ExecutablePath)\" }"
    return subprocess.run(["powershell", "-NoProfile", "-Command", find], capture_output=True, text=True, env=ENV).stdout.split("\n")[0].strip()
check("the agent goes on after that", says(one, 3) == version); before = serving()
install("pwsh"); third = has()
check("a newer one takes its place while an agent uses it", all(third.get(n) not in (None, first[n]) for n in ("thirdhand.exe", "app-store.exe")), third)
check("the agent goes on", says(one, 2) == version)
now = serving(); at = pathlib.Path(now.partition(" ")[2] or "none")
check("with the newer one, in another process", now.split(" ")[0] != before.split(" ")[0] and at.is_file() and hashlib.sha256(at.read_bytes()).hexdigest() == third["thirdhand.exe"], (before, now))
runs = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-CimInstance Win32_Process -Filter \"Name like 'thirdhand%'\" | ForEach-Object CommandLine) -join '; '"], capture_output=True, text=True).stdout
print("      runs:", runs.strip(), flush=True)
one.stdin.close(); one.wait(20); subprocess.run([home / "thirdhand.exe", "quit"], capture_output=True, timeout=20)
install("powershell"); check("and nothing old is left once no agent runs it", set(has()) == {"thirdhand.exe", "app-store.exe", "LICENSE"}, has())
subprocess.run([home / "thirdhand.exe", "quit"], capture_output=True, timeout=20)


def images():
    """The file of each thirdhand that runs, by the name that it has now."""
    k, u, found = ctypes.WinDLL("kernel32"), ctypes.c_ulong, []; k.OpenProcess.restype = ctypes.c_void_p
    ids = (u * 8192)(); n = u(); ctypes.WinDLL("psapi").EnumProcesses(ids, ctypes.sizeof(ids), ctypes.byref(n))
    for pid in ids[: n.value // 4]:
        if not (h := k.OpenProcess(0x1000, 0, pid)): continue
        name = ctypes.create_unicode_buffer(1024); size = u(1024)
        if k.QueryFullProcessImageNameW(ctypes.c_void_p(h), 0, name, ctypes.byref(size)) and "thirdhand" in pathlib.Path(name.value).name.lower(): found.append((pid, pathlib.Path(name.value)))
        k.CloseHandle(ctypes.c_void_p(h))
    return found
def serves(pid): return " serve" in subprocess.run(["powershell", "-NoProfile", "-Command", f"(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine"], capture_output=True, text=True, env=ENV).stdout
def clear(at):
    """Nothing runs, and 0.3.2 lies there."""
    until = time.time() + 30
    while images() and time.time() < until:
        for exe in {file for _, file in images()}: subprocess.run([exe, "quit"], capture_output=True, timeout=30)
        time.sleep(.3)
    if images(): sys.exit(f"still running: {images()}")
    shutil.rmtree(at, ignore_errors=True); at.mkdir(parents=True)
    with zipfile.ZipFile(sys.argv[3]) as z: z.extract("thirdhand.exe", at)
def former(turn, at):
    """An agent asks 0.3.2 something all the time, so it is started again as soon as it was ended."""
    clear(at); was = hashlib.sha256((at / "thirdhand.exe").read_bytes()).hexdigest()
    a = subprocess.Popen([at / "thirdhand.exe", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE); over, said = threading.Event(), []
    def asks():
        while not over.is_set(): said.append(says(a, len(said) + 1)); time.sleep(.01)
    t = threading.Thread(target=asks); t.start(); time.sleep(1); out = install("powershell"); time.sleep(1); over.set(); t.join(30)
    old = [pid for pid, file in images() if pid != a.pid and hashlib.sha256(file.read_bytes()).hexdigest() == was and serves(pid)]
    check(f"round {turn}: it was at work before, and has ended", "0.3.2" in said and not old and not out.stderr.strip(), (said[:3], old, out.stderr[-300:]))
    return a, said, out.stdout.strip().split("\n")[-1]
def without_a_desktop():
    """As over SSH: the same account, but not where the person sits."""
    clear(home); told = there / "told.txt"; done = there / "done"; was = hashlib.sha256((home / "thirdhand.exe").read_bytes()).hexdigest()
    does = f"[Diagnostics.Process]::GetCurrentProcess().SessionId > '{told}'; try {{ irm http://127.0.0.1:{web.server_port}/install.ps1 | iex *>> '{told}' }} catch {{ ('threw: ' + $_) >> '{told}' }}; 'x' > '{done}'"
    code = base64.b64encode(does.encode("utf-16-le")).decode()
    task = f"Register-ScheduledTask thirdhand-try -Force -Action (New-ScheduledTaskAction -Execute powershell -Argument '-NoProfile -EncodedCommand {code}') -Principal (New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U) | Start-ScheduledTask"
    out = subprocess.run(["powershell", "-NoProfile", "-Command", task], capture_output=True, text=True, env=ENV); until = time.time() + 180
    while not done.exists() and time.time() < until: time.sleep(.2)
    said = told.read_text("utf-16") if told.exists() else ""; print("     ", " ".join((said + out.stderr).split())[:900], flush=True)
    # Written to a file, its lines are broken where a window would end.
    check("without a desktop it is installed, and the last lines say that it couldn't start", said.split()[:1] == ["0"] and all("".join(part.split()) in "".join(said.split()) for part in (f"Third Hand {version} is in", "It couldn't be started from here", f'& "{home}\\thirdhand.exe" quit', "claude mcp add")), out.stderr)
    check("and it is the new one", hashlib.sha256((home / "thirdhand.exe").read_bytes()).hexdigest() != was)
def late(at):
    """0.3.2 was started just before its file was exchanged, and gets to its pipe only once the installer is done."""
    clear(at); p = subprocess.Popen([at / "thirdhand.exe", "serve"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=4)
    out = install("powershell"); held = p.poll() is None; ctypes.WinDLL("ntdll").NtResumeProcess(ctypes.c_void_p(int(p._handle)))
    try: p.wait(15)
    except subprocess.TimeoutExpired: pass
    check("one that was only just starting gives way", held and p.poll() is not None and not out.stderr.strip(), (held, p.poll(), out.stderr[-300:])); p.kill(); p.wait()
    a = agent(); check("and the new one is there", says(a, 1) == version); a.kill(); a.wait()
if len(sys.argv) > 3:
    assert version != "0.3.2", "then nobody could tell them apart"
    late(home); without_a_desktop()
    if sys.argv[4:] == ["late"]: print("BAD:", BAD, flush=True); os._exit(bool(BAD))
    for turn in range(5):
        a, said, last = former(turn, home); check("no agent has to change anything", "settings" not in last, last); check("and the same agent goes on with the new one", said[-1] == version, said[-5:]); a.kill(); a.wait()
    first = home.parent.parent / "thirdhand"
    for turn in range(3):
        a, said, last = former(f"first tries, {turn}", first)
        check("the last line says what to change", last == f"If an agent's settings name {first}\\thirdhand.exe, change that to {home}\\thirdhand.exe. Until then it has no Third Hand.", last); a.kill(); a.wait()
        check("it can't be started again there", not (first / "thirdhand.exe").exists(), list(first.glob("*")))
        subprocess.run([home / "thirdhand.exe", "quit"], capture_output=True, timeout=30)
print("BAD:", BAD, flush=True); sys.stdout.flush(); os._exit(bool(BAD))
