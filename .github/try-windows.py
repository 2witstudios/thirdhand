"""try-windows.py <folder> <version>: whether a build for release starts on a hosted machine, brings the C runtime with it,
and tells its version, also in its file, where PurePoint looks for it. It doesn't notice another library that Windows lacks and the hosted machine has. It asks thirdhand
nothing about any app."""
import ctypes, json, os, struct, pathlib, subprocess, sys, threading

folder, version = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
if os.environ.get("GITHUB_ACTIONS") != "true": sys.exit("It starts thirdhand, so only on a hosted machine.")
for name in ("thirdhand.exe", "app-store.exe"):
    # What the C runtime of a developer's machine is called. A new Windows doesn't have it.
    found = [dll for dll in (b"vcruntime", b"msvcp", b"api-ms-win-crt") if dll in (folder / name).read_bytes().lower()]
    if found: sys.exit(f"{name} needs {found}, which a new Windows may not have")
helped = subprocess.run([folder / "app-store.exe"], capture_output=True, text=True, timeout=20)
if "app-store" not in helped.stdout + helped.stderr: sys.exit(f"app-store.exe doesn't say what it does: {helped}")

file = str(folder / "thirdhand.exe"); of = ctypes.WinDLL("version"); long = of.GetFileVersionInfoSizeW(file, None)
if not long: sys.exit("thirdhand.exe has no version in its file, so PurePoint would take it for 0.3.2 or older and never join it")
info, at, size = ctypes.create_string_buffer(long), ctypes.c_void_p(), ctypes.c_uint(); of.GetFileVersionInfoW(file, 0, long, info)
of.VerQueryValueW(info, "\\", ctypes.byref(at), ctypes.byref(size)); fixed = struct.unpack("<13I", ctypes.string_at(at, 52)) if size.value == 52 else (0,) * 13
says = f"{fixed[2] >> 16}.{fixed[2] & 0xFFFF}.{fixed[3] >> 16}"
if says != version or fixed[7]: sys.exit(f"thirdhand.exe should say {version} in its file, and no mark: {says}, {fixed[7]:#x}")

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
