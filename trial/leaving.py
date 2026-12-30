"""leaving.py <zip> <version>: the failed exchange of app/windows/tests/install.py, 20 rounds each of two kinds, with every answer printed.
after:  as the red check did, the agent asks from the moment install.ps1 has come back, again and again for half a second.
during: it asks all the while install.ps1 runs too, so it also meets the ending itself.
old:    the same with a process of 12 s. Its preview is hidden by then, so it ends at once, and the agent can start another in the middle of the exchange.
newer:  as old, but the exchange works.
The first run (52682901735) began each round with a process that was just leaving, so its rounds of "after" had none for install.ps1 to end."""
import functools, hashlib, http.server, json, os, pathlib, shutil, subprocess, sys, tempfile, threading, time, zipfile

if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("It installs Third Hand, so only on a hosted machine.")
given, version = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
home = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/thirdhand"; exe = home / "thirdhand.exe"
there = pathlib.Path(tempfile.mkdtemp())
quiet = type("Quiet", (http.server.SimpleHTTPRequestHandler,), {"log_message": lambda *a: None})
web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(quiet, directory=str(there)))
threading.Thread(target=web.serve_forever, daemon=True).start()
script = pathlib.Path("app/windows/install.ps1").read_text(encoding="utf8"); real = "https://github.com/2witstudios/thirdhand/releases/latest/download'"
assert script.count(real) == 1
(there / "install.ps1").write_text(script.replace(real, f"http://127.0.0.1:{web.server_port}'"), encoding="utf8")
ENV = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}


def sums(): (there / "SHA256SUMS").write_bytes(f"{hashlib.sha256((there / given.name).read_bytes()).hexdigest()}  {given.name}\n".encode())
def install():
    line = f"irm http://127.0.0.1:{web.server_port}/install.ps1 | iex"
    return subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Restricted", "-Command", line], capture_output=True, text=True, timeout=180, env=ENV)
def has(): return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in home.glob("*")}
def says(a, n):
    hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "try", "version": "0"}}
    a.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": "initialize", "params": hello}).encode() + b"\n"); a.stdin.flush()
    text = a.stdout.readline(); said = json.loads(text or b"{}")
    return "ok" if said.get("result", {}).get("serverInfo", {}).get("version") == version else said.get("error", {}).get("message") or repr(text)
def serving():
    find = "Get-CimInstance Win32_Process -Filter \"Name like 'thirdhand%'\" | Where-Object CommandLine -match ' serve' | ForEach-Object { \"$($_.ProcessId) $($_.ExecutablePath)\" }"
    return [x.strip() for x in subprocess.run(["powershell", "-NoProfile", "-Command", find], capture_output=True, text=True, env=ENV).stdout.splitlines() if x.strip()]
def image(pid):
    """What the file that this process runs is called now, also after a rename. ExecutablePath of Get-CimInstance may still say what it was called."""
    import ctypes; k = ctypes.windll.kernel32; k.OpenProcess.restype = ctypes.c_void_p
    h = k.OpenProcess(0x1000, False, int(pid)); size = ctypes.c_uint32(1000); text = ctypes.create_unicode_buffer(1000)
    ok = h and k.QueryFullProcessImageNameW(ctypes.c_void_p(h), 0, text, ctypes.byref(size)); k.CloseHandle(ctypes.c_void_p(h)); return text.value if ok else ""
def named(files):
    """Each file by what is in it, and not by its name."""
    kinds = {first["thirdhand.exe"]: "old thirdhand", first["app-store.exe"]: "old app-store", NEW["thirdhand.exe"]: "NEW thirdhand", NEW["app-store.exe"]: "NEW app-store", first["LICENSE"]: "licence"}
    return {name: kinds.get(of, "NOT WHOLE") for name, of in sorted(files.items())}
def asks(a, until, rows, zero):
    n = 1
    while not until():
        n += 1; began = time.perf_counter(); said = says(a, n); rows.append((round((began - zero) * 1000, 1), round((time.perf_counter() - began) * 1000, 1), said))


shutil.copy(given, there / given.name); sums(); assert install().returncode == 0
first = has()
# The newer one: a byte more at the end of each program.
with zipfile.ZipFile(given) as old, zipfile.ZipFile(there / "next.zip", "w", zipfile.ZIP_DEFLATED) as new:
    for name in old.namelist(): new.writestr(name, old.read(name) + (b"\0" if name.endswith(".exe") else b""))
newer = there / "next.zip"
with zipfile.ZipFile(newer) as z: NEW = {n: hashlib.sha256(z.read(n)).hexdigest() for n in z.namelist()}
STOP = []
heard, twice = {}, 0
for kind in ("newer",):
    for n in range(20):
        # Each round begins with what was installed first.
        if exe.exists(): subprocess.run([exe, "quit"], capture_output=True, timeout=20)
        time.sleep(1)
        if has() != first:
            shutil.rmtree(home); shutil.copy(given, there / given.name); sums(); assert install().returncode == 0 and has() == first
        shutil.copy(newer, there / given.name); sums()
        a = subprocess.Popen([exe, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE); guard = threading.Timer(120, a.kill); guard.start()
        begins = says(a, 1); time.sleep(12 if kind != "after" else 1); rows, over = [], threading.Event(); zero = time.perf_counter()
        with open(home / "app-store.exe", "rb") if kind != "newer" else open(given, "rb"):
            if kind != "after":
                asker = threading.Thread(target=asks, args=(a, over.is_set, rows, zero)); asker.start()
            out = install(); back = time.perf_counter()
        if kind != "after": time.sleep(2.5); over.set(); asker.join()
        else: asks(a, lambda: time.perf_counter() - back > 0.5, rows, zero)
        bad = [r for r in rows if r[2] != "ok"]; pairs = sum(x[2] != "ok" and y[2] != "ok" for x, y in zip(rows, rows[1:])); twice += pairs
        for r in bad: heard[kind, r[2]] = heard.get((kind, r[2]), 0) + 1
        print(f"{kind} {n + 1}: first {begins}; exchange failed: {out.returncode != 0 or bool(out.stderr.strip())}; back at {(back - zero) * 1000:.0f} ms; "
              f"files as before: {has() == first} {'' if has() == first else sorted(has())}; asked {len(rows)}, errors {len(bad)}, two in a row {pairs}, last {rows[-1][2]}", flush=True)
        if out.stderr.strip(): print("      install.ps1:", " ".join(out.stderr.split())[:260], flush=True)
        for r in bad[:8]: print(f"      at {r[0]} ms, after {r[1]} ms: {r[2]}", flush=True)
        slow = max(rows, key=lambda r: r[1]); print(f"      slowest: at {slow[0]} ms, after {slow[1]} ms: {slow[2]}", flush=True)
        # What ag-odo1xxdu wants to see before anything is signed.
        def stop(what, ok, more=""):
            if not ok: STOP.append(f"{kind} {n + 1}: {what}"); print("      STOP", what, more, flush=True)
        now, runs = has(), serving(); failed = out.returncode != 0 or bool(out.stderr.strip())
        stop("a program is missing or not whole", all(now.get(p) in (first[p], NEW[p]) for p in ("thirdhand.exe", "app-store.exe")), named(now))
        if now != first or kind == "newer": print("      files:", named(now), "runs:", runs, flush=True)
        if "Third Hand is in" in out.stdout: stop("it says it is there, and one is the old one", all(now.get(p) == NEW[p] for p in ("thirdhand.exe", "app-store.exe")), named(now))
        stop("the right way it went", failed == (kind != "newer"), " ".join((out.stdout + out.stderr).split())[:300])
        if not failed:
            at = pathlib.Path(runs[0].partition(" ")[2]) if len(runs) == 1 else None
            stop("the process that stays isn't the new one", at and at.is_file() and hashlib.sha256(at.read_bytes()).hexdigest() == NEW["thirdhand.exe"], runs)
        for one_that_runs in runs:
            at = pathlib.Path(image(one_that_runs.split(" ")[0])); of = hashlib.sha256(at.read_bytes()).hexdigest() if at.is_file() else ""
            print("      really runs:", at.name, "=", named({"it": of})["it"], flush=True)
            if not failed: stop("the process that stays is the old one", of == NEW["thirdhand.exe"], at.name)
        late = [r for r in bad if r[0] > (back - zero) * 1000 + 2000]; stop("no answer 2 s after install.ps1", not late and says(a, 10**6) == "ok", late[:3])
        a.stdin.close(); a.wait(20); guard.cancel()
        if now != first:
            # Once more without the fault, and nobody asks.
            again = install(); left = has()
            print("      once more:", named(left), again.stderr.strip()[:200], flush=True)
            stop("once more doesn't put it right", again.returncode == 0 and not again.stderr.strip() and left == NEW, named(left))
subprocess.run([exe, "quit"], capture_output=True, timeout=20)
print("HEARD:"); [print(f"  {count} x {kind}: {words}") for (kind, words), count in heard.items()]
print("two errors in a row:", twice); print("STOP:", STOP, flush=True); os._exit(0)
