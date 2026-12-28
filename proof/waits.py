"""How late macOS ends a wait of 20 ms, in each way that the comparison starts something. It ends with 1 if one of them is late: what a hosted
machine's runner starts itself is, by 20 to 30 ms in the middle, and then the tools can't be compared.

  waits.py            here, in a program started from here as the tools and the person are, and in an app that macOS opens as it does the prototype
"""
import os, pathlib, plistlib, subprocess, sys, tempfile, time
MOST = 10  # ms, in the middle. Started rightly it was 5.0 (run 52198694842)

def late(seconds=.02, times=40):
    """The middle and the most, in ms over what was asked."""
    took = []
    for _ in range(times): t = time.perf_counter(); time.sleep(seconds); took.append((time.perf_counter() - t - seconds) * 1000)
    return sorted(took)[times // 2], max(took)

def in_an_app():
    at = pathlib.Path(tempfile.mkdtemp()); app = at / "Waits.app/Contents"; (app / "MacOS").mkdir(parents=True); said = at / "said"
    (app / "Info.plist").write_bytes(plistlib.dumps({"CFBundleIdentifier": "dev.purepoint.proof.waits", "CFBundleName": "Waits", "CFBundleExecutable": "waits", "CFBundlePackageType": "APPL", "LSUIElement": True}))
    program = app / "MacOS/waits"; program.write_text(f"#!/bin/bash\n'{sys.executable}' '{pathlib.Path(__file__).resolve()}' --one > '{said}'\n"); program.chmod(0o755)
    subprocess.run(["open", "-g", "-n", "-W", app.parent], check=True, timeout=30); return said.read_text()

if __name__ == "__main__":
    if "--one" in sys.argv: print(*late()); sys.exit()
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens an app: only on a hosted machine")
    ways = {"here": " ".join(map(str, late())), "in a program started from here": subprocess.run([sys.executable, __file__, "--one"], check=True, capture_output=True, text=True).stdout, "in an app that macOS opens": in_an_app()}
    middles = []
    for way, said in ways.items(): middle, most = map(float, said.split()); middles.append(middle); print(f"a wait of 20 ms {way}: {middle:.1f} ms late in the middle, {most:.1f} at most", flush=True)
    if max(middles) > MOST: sys.exit(f"FAILED: more than {MOST} ms late in the middle")
