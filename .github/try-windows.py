"""try-windows.py <folder> <version>: whether a build for release starts on a hosted machine, brings the C runtime with it,
and tells its version. It doesn't notice another library that Windows lacks and the hosted machine has. It asks thirdhand
nothing about any app."""
import json, os, pathlib, subprocess, sys, threading

folder, version = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("It starts thirdhand, so only on a hosted machine.")
for name in ("thirdhand.exe", "app-store.exe"):
    # What the C runtime of a developer's machine is called. A new Windows doesn't have it.
    found = [dll for dll in (b"vcruntime", b"msvcp", b"api-ms-win-crt") if dll in (folder / name).read_bytes().lower()]
    if found: sys.exit(f"{name} needs {found}, which a new Windows may not have")
helped = subprocess.run([folder / "app-store.exe"], capture_output=True, text=True, timeout=20)
if "app-store" not in helped.stdout + helped.stderr: sys.exit(f"app-store.exe doesn't say what it does: {helped}")

agent = subprocess.Popen([folder / "thirdhand.exe", "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
threading.Timer(30, agent.kill).start()
hello = {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "try", "version": "0"}}
agent.stdin.write(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": hello}).encode() + b"\n")
agent.stdin.flush()
line = agent.stdout.readline()
subprocess.run([folder / "thirdhand.exe", "quit"], capture_output=True, timeout=20)
agent.kill()
told = json.loads(line or b"{}").get("result", {}).get("serverInfo", {}).get("version")
if told != version: sys.exit(f"it should tell version {version}: {line}")
print(f"thirdhand.exe and app-store.exe {version} start, and bring the C runtime with them", flush=True)
os._exit(0)
