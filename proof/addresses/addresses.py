"""What browsers say the address of a page is, in the record they keep for accessibility. Hosted machines only.
  addresses.py BROWSER...     chrome, edge, firefox, safari"""
import json, os, pathlib, shutil, subprocess, sys, tempfile, time, urllib.parse
import pages
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parents[1]; WINDOWS = sys.platform == "win32"
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens browsers. Run it on a hosted machine, through a workflow")
APPS = {"chrome": ("Google Chrome", "Google/Chrome/Application/chrome.exe"), "edge": ("Microsoft Edge", "Microsoft/Edge/Application/msedge.exe"),
        "firefox": ("Firefox", "Mozilla Firefox/firefox.exe"), "safari": ("Safari", None)}
OUT = ROOT / "proof/out/addresses"; OUT.mkdir(parents=True, exist_ok=True)

def cases(browser, a, b):
    """(what, address, seconds to look, extra arguments, all)"""
    dotted, article = a.replace("localhost", "localhost."), urllib.parse.quote(f"{a}/article", safe="")
    yield "a plain page", f"{a}/plain", 4, [], False
    yield "a dot after the host", f"{dotted}/plain", 4, [], False
    yield "view-source", f"view-source:{a}/plain", 4, [], False
    yield "blob", f"{a}/blob", 4, [], False
    yield "data", f"{a}/data", 4, [], False
    if browser in ("chrome", "edge"): yield "filesystem", f"{a}/filesystem", 6, [], False
    if browser == "firefox": yield "reader view", f"about:reader?url={article}", 5, [], False
    if browser == "edge": yield "reader view", f"read://{a.replace('://', '_').replace(':', '_')}/?url={article}", 5, [], False
    if browser == "safari": yield "reader view", f"{a}/article", 6, [], False
    if browser in ("chrome", "edge"): yield "developer tools beside it", f"{a}/plain", 8, ["--auto-open-devtools-for-tabs"], False
    if browser == "firefox": yield "developer tools beside it", f"{a}/plain", 8, ["-devtools"], False
    yield "frames", f"{a}/frames", 6, [], False
    yield "prompt()", f"{a}/prompt", 5, [], True
    yield "a redirect", f"{a}/redirect", 9, [], False

def start(browser, url, extra):
    """Answers with the browser's process, and what ends it."""
    name, exe = APPS[browser]; profile = tempfile.mkdtemp(prefix="proof-")
    if browser in ("chrome", "edge"): args = [f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-sync", "--use-mock-keychain", "--force-renderer-accessibility", *extra, url]
    else:
        (pathlib.Path(profile) / "user.js").write_text('user_pref("browser.aboutwelcome.enabled", false); user_pref("datareporting.policy.dataSubmissionEnabled", false); user_pref("browser.shell.checkDefaultBrowser", false); user_pref("termsofuse.bypassNotification", true);\n')
        args = ["-no-remote", "-profile", profile, *extra, url]
    if WINDOWS:
        at = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], exe)).exists()); subprocess.Popen([at, *args])
        def end(): subprocess.run(["taskkill", "/f", "/t", "/im", at.name], capture_output=True); time.sleep(1); shutil.rmtree(profile, ignore_errors=True)
        return at.stem, end
    subprocess.run(["open", "-n", "-a", name, *([url] if browser == "safari" else ["--args", *args])], check=True)
    process = f"/{name}.app/Contents/MacOS/"
    def end(): subprocess.run(["pkill", "-9", "-f", process]); time.sleep(1); shutil.rmtree(profile, ignore_errors=True)
    for _ in range(100):
        found = [l.split()[0] for l in subprocess.run(["ps", "-axo", "pid=,command="], capture_output=True, text=True).stdout.splitlines() if process in l and "Helper" not in l and "plugin-container" not in l]
        if found: return found[0], end
        time.sleep(.1)
    end(); sys.exit(f"{name} didn't start")

def record(who, seconds, everything):
    tool = ["powershell", "-NoProfile", "-File", HERE / "record.ps1"] if WINDOWS else [ROOT / "build/record"]
    out = subprocess.run([*map(str, tool), who, str(seconds), *(["all"] if everything else [])], capture_output=True, text=True, encoding="utf-8", timeout=seconds + 60)
    if out.stderr: print("   ", out.stderr[:600])
    return [json.loads(l) for l in out.stdout.splitlines() if l.startswith("{")]

def brief(line, everything):
    for w in line["windows"]:
        print(f"    {line['ms']:>5} ms  window “{w['title']}”" + (f", its document {w['document']}" if w.get("document") else ""))
        for i, p in enumerate(w["pages"]): print(f"              page {i}{f' in {p['in']}' if p['in'] >= 0 else ''}: url {p['url']!r}{f', document {p['document']!r}' if p.get('document') else ''}, named {p['name']!r}, holds {p['holds']!r}")
        for f in w["fields"]: print("              field", {k: v for k, v in f.items() if v != ""})
        if everything: print("              around it:", w["others"][:60])

def main(browsers):
    a, b = pages.serve(); print(f"A is {a}, B is {b}")
    for browser in browsers:
        for what, url, seconds, extra, everything in cases(browser, a, b):
            print(f"- {browser}, {what}: {url}", flush=True); who, end = start(browser, url, extra)
            try:
                time.sleep(0 if what == "a redirect" else 2)
                lines = record(who, seconds, everything)
                if what == "reader view" and browser == "safari":
                    print("    before Reader:"); brief(lines[-1], False); print("   ", subprocess.run([str(ROOT / "build/record"), "press", who, "Show Reader"], capture_output=True, text=True).stdout); lines = record(who, 3, False)
                (OUT / f"{browser}-{what.replace(' ', '-').replace('()', '')}.jsonl").write_text("".join(json.dumps(l) + "\n" for l in lines), encoding="utf-8")
                # What changes as it goes is the point of a redirect; of the others, where it ended.
                for l in lines if what == "a redirect" else lines[-1:]: brief(l, everything)
            except Exception as e: print("    FAILED:", repr(e)[:400])
            finally:
                if not WINDOWS: subprocess.run(["screencapture", "-x", OUT / f"{browser}-{what.replace(' ', '-').replace('()', '')}.png"])
                end()

if __name__ == "__main__": main(sys.argv[1:])
