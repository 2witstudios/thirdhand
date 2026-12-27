"""Builds thirdhand wrong in four ways, one for each patch here: each breaks a promise to the person, and the witness
must notice. The programs end up in build/broken/<name>. Build thirdhand itself first."""
import concurrent.futures, os, pathlib, shutil, subprocess, sys
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parents[2]; MAC = sys.platform == "darwin"
PATCHES = sorted((HERE / ("mac" if MAC else "windows")).glob("*.patch"))
run = lambda *a, **k: subprocess.run([str(x) for x in a], check=True, **k)

def patched(patch):
    """A copy of the source with one thing broken. A patch that no longer fits is an error."""
    at = ROOT / "build/broken" / patch.stem; shutil.rmtree(at, ignore_errors=True); at.mkdir(parents=True)
    source = "Sources" if MAC else "windows"; shutil.copytree(ROOT / source, at / source, ignore=shutil.ignore_patterns("target"))
    run("git", "apply", "--ignore-whitespace", f"--directory={at.relative_to(ROOT).as_posix()}", patch, cwd=ROOT); return at

def mac(patch):
    at = patched(patch); app = at / "thirdhand.app"; shutil.copytree(ROOT / "build/thirdhand.app", app)
    run("swiftc", "-O", "-swift-version", "5", *(at / "Sources").glob("*.swift"), "-o", app / "Contents/MacOS/thirdhand")
    run("codesign", "--force", "--options", "runtime", "--sign", os.environ.get("SIGN_IDENTITY", "-"), app)

def windows(patch):
    at = patched(patch)
    with (at / "windows/Cargo.toml").open("a") as f: f.write("\n[workspace]\n")  # not part of ours
    run("cargo", "build", "--release", "--quiet", "--bin", "thirdhand", "--target-dir", ROOT / "build/target", cwd=at / "windows")
    shutil.copy(ROOT / "build/target/release/thirdhand.exe", at)

if MAC:
    with concurrent.futures.ThreadPoolExecutor() as side_by_side: list(side_by_side.map(mac, PATCHES))
else:
    for p in PATCHES: windows(p)  # they share what they are built from
