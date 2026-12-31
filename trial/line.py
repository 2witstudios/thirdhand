"""line.py <powershell|pwsh> <X64|ARM64>: only on a hosted PC. The released version by the lines in its notes: installed, asked, installed again, removed."""
import hashlib, io, json, os, pathlib, subprocess, sys, urllib.request, zipfile

if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("only on a hosted machine")
shell, chip = sys.argv[1:]; version = os.environ["VERSION"]; home = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/thirdhand"; BAD = []
at = "https://github.com/2witstudios/thirdhand/releases/latest/download"
LINE = f"irm {at}/install.ps1 | iex"; QUIT = r'& "$env:LOCALAPPDATA\Programs\thirdhand\thirdhand.exe" quit'
REMOVE = QUIT + "\nStart-Sleep 1\n" + r'Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\thirdhand"'
ENV = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}


def check(what, ok, more=""):
    print("ok  " if ok else "FAIL", what, "" if ok else more, flush=True)
    if not ok: BAD.append(what)
def run(text):
    out = subprocess.run([shell, "-NoProfile", "-Command", text], capture_output=True, text=True, timeout=120, env=ENV)
    print("     ", " ".join((out.stdout + out.stderr).split())[:400], flush=True); return out
def has(): return {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in home.glob("*")} if home.exists() else {}
def answers():
    hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "try", "version": "0"}}
    a = subprocess.Popen([home / "thirdhand.exe", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    a.stdin.write(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": hello}).encode() + b"\n"); a.stdin.flush()
    said = json.loads(a.stdout.readline() or b"{}"); a.stdin.close(); a.wait(20); return said.get("result", {}).get("serverInfo", {}).get("version") or said


name = f"thirdhand-windows-{chip.lower()}.zip"; got = urllib.request.urlopen(f"{at}/{name}").read()
check(f"{name} is the one that was tested", hashlib.sha256(got).hexdigest() == os.environ[chip])
with zipfile.ZipFile(io.BytesIO(got)) as z: want = {n: hashlib.sha256(z.read(n)).hexdigest() for n in z.namelist()}
out = run(LINE); check("the install line", out.returncode == 0 and f"Third Hand {version} is in" in out.stdout and has() == want, has())
said = answers(); check(f"an agent is answered by {version}", said == version, said)
run(QUIT); out = run(LINE); run(QUIT); check("the same line again", out.returncode == 0 and has() == want, has())
said = answers(); check("and it answers", said == version, said)
out = run(REMOVE); check("the lines for removing", not home.exists(), (has(), out.stderr[:300]))
print("BAD:", BAD, flush=True); sys.stdout.flush(); os._exit(bool(BAD))
