"""install.py <zip> <version>: what a release has for this PC is put there by install.ps1 as people run it, exchanged for a newer one
while an agent uses it, and left as it is if a download is broken. It installs, so it runs on hosted machines alone."""
import functools, hashlib, http.server, json, os, pathlib, shutil, subprocess, sys, tempfile, threading, time, zipfile

if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("It installs Third Hand, so only on a hosted machine.")
given, version = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
own = pathlib.Path(__file__).parent; home = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/thirdhand"
there = pathlib.Path(tempfile.mkdtemp()); BAD = []
quiet = type("Quiet", (http.server.SimpleHTTPRequestHandler,), {"log_message": lambda *a: None})
web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(quiet, directory=str(there)))
threading.Thread(target=web.serve_forever, daemon=True).start()
# The script as it is released, but for where it downloads from.
script = (own.parent / "install.ps1").read_text(encoding="utf8"); real = "https://github.com/2witstudios/thirdhand/releases/latest/download'"
assert script.count(real) == 1
(there / "install.ps1").write_text(script.replace(real, f"http://127.0.0.1:{web.server_port}'"), encoding="utf8")


def check(what, ok, more=""):
    print("ok  " if ok else "FAIL", what, "" if ok else more, flush=True)
    if not ok: BAD.append(what)
def sums(of=None): (there / "SHA256SUMS").write_bytes(f"{of or hashlib.sha256((there / given.name).read_bytes()).hexdigest()}  {given.name}\n".encode())
# As on a Windows that nobody has changed: no script file may run. And without the modules of the PowerShell that started this.
ENV = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}
def install(shell, env=ENV):
    line = f"{'Get-ExecutionPolicy; ' if env else ''}irm http://127.0.0.1:{web.server_port}/install.ps1 | iex"
    out = subprocess.run([shell, "-NoProfile", "-ExecutionPolicy", "Restricted", "-Command", line], capture_output=True, text=True, timeout=180, env=env)
    if env: check(f"{shell} lets no script file run", out.stdout.startswith("Restricted"), out.stdout[:80])
    print("     ", " ".join((out.stdout + out.stderr).split())[:600], flush=True); return out
def has(): return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in home.glob("*")} if home.exists() else {}
def agent():
    a = subprocess.Popen([home / "thirdhand.exe", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE); threading.Timer(300, a.kill).start(); return a
def says(a, n):
    hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "try", "version": "0"}}
    a.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": "initialize", "params": hello}).encode() + b"\n"); a.stdin.flush()
    said = json.loads(a.stdout.readline() or b"{}"); return said.get("result", {}).get("serverInfo", {}).get("version") or said
def goes_on(what, a, n):
    # A question that comes just as the old process ends is told that it isn't known whether it was done (docs/updating.md). It does so a moment
    # after `quit` has its answer, so that is waited for.
    end = time.monotonic() + 10
    while (left := serving()) and time.monotonic() < end: pass
    check("the one before has ended", not left, left); said = says(a, n); check(what, said == version, said)


check("nothing is there before", not has(), has())
shutil.copy(given, there / given.name); sums("0" * 64)
out = install("powershell"); check("a broken download changes nothing, and says so", "broken" in out.stdout + out.stderr and not has(), has())
sums(); out = install("powershell"); first = has()
check("it is installed", set(first) == {"thirdhand.exe", "app-store.exe", "LICENSE"} and f"{home}" in out.stdout, first)
told = subprocess.run([home / "app-store.exe"], capture_output=True, text=True, timeout=20); check("app-store.exe starts", "app-store" in told.stdout + told.stderr)
one = agent(); said = says(one, 1); check("an agent is answered, by this version", said == version, said)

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
goes_on("the agent goes on after that", one, 3); before = serving()
install("pwsh"); third = has()
check("a newer one takes its place while an agent uses it", all(third.get(n) not in (None, first[n]) for n in ("thirdhand.exe", "app-store.exe")), third)
goes_on("the agent goes on", one, 2)
now = serving(); at = pathlib.Path(now.partition(" ")[2] or "none")
check("with the newer one, in another process", now.split(" ")[0] != before.split(" ")[0] and at.is_file() and hashlib.sha256(at.read_bytes()).hexdigest() == third["thirdhand.exe"], (before, now))
runs = subprocess.run(["powershell", "-NoProfile", "-Command", "(Get-CimInstance Win32_Process -Filter \"Name like 'thirdhand%'\" | ForEach-Object CommandLine) -join '; '"], capture_output=True, text=True).stdout
print("      runs:", runs.strip(), flush=True)
one.stdin.close(); one.wait(20); subprocess.run([home / "thirdhand.exe", "quit"], capture_output=True, timeout=20)
# As it is if a program that was started from PowerShell 7 starts Windows PowerShell: with that one's modules, among which it doesn't find all
# of its own.
check("this has the modules of PowerShell 7", any("powershell\\7" in v.lower() for k, v in os.environ.items() if k.upper() == "PSMODULEPATH"))
os.remove(home / "app-store.exe"); out = install("powershell", None)
check("it is installed also from there, and nothing old is left once no agent runs it", not out.returncode and set(has()) == {"thirdhand.exe", "app-store.exe", "LICENSE"}, has())
subprocess.run([home / "thirdhand.exe", "quit"], capture_output=True, timeout=20)
print("BAD:", BAD, flush=True); sys.stdout.flush(); os._exit(bool(BAD))
