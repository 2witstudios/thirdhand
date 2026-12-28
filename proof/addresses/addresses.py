"""What browsers say the address of a page is, in the record they keep for accessibility. Hosted machines only.
  addresses.py BROWSER... [only WHAT...]     chrome, edge, firefox, safari; WHAT is the start of a case's name"""
import json, os, pathlib, shutil, subprocess, sys, tempfile, time, urllib.parse
import pages
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parents[1]; WINDOWS = sys.platform == "win32"
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted": sys.exit("this opens browsers. Run it on a hosted machine, through a workflow")
if not WINDOWS: sys.path.insert(0, str(ROOT / "bench")); from here import picture
APPS = {"chrome": ("Google Chrome", "Google/Chrome/Application/chrome.exe"), "edge": ("Microsoft Edge", "Microsoft/Edge/Application/msedge.exe"),
        "firefox": ("Firefox", "Mozilla Firefox/firefox.exe"), "safari": ("Safari", None)}
OUT = ROOT / "proof/out/addresses"; OUT.mkdir(parents=True, exist_ok=True)

def cases(browser, a, b):
    """(what, address, seconds to look, extra arguments, what to do once the page is there: keys on Windows, a menu item on a Mac, an address to go to on Windows)"""
    chromium = browser in ("chrome", "edge"); dotted, article = a.replace("localhost", "localhost."), urllib.parse.quote(f"{a}/article", safe="")
    yield "a plain page", f"{a}/plain", 4, [], None
    yield "a dot after the host", f"{dotted}/plain", 4, [], None
    # Chromium's browsers don't open one that is handed to them.
    if chromium: yield "view-source", f"{a}/plain", 4, [], ("", "View Source", f"view-source:{a}/plain")
    if browser == "firefox": yield "view-source", f"view-source:{a}/plain", 4, [], None
    yield "blob", f"{a}/blob", 4, [], None
    yield "a frame of data", f"{a}/data", 4, [], None
    yield "a page of data", "data:text/html,<title>Data page</title><h1>Data page</h1><input aria-label=Card>", 4, [], None
    if chromium: yield "filesystem", f"{a}/filesystem", 6, [], None
    if browser == "firefox": yield "reader view", f"about:reader?url={article}", 5, [], None
    if browser == "edge": yield "reader view", f"{a}/article", 6, [], ("{F9}", "Immersive Reader", "")
    if browser == "safari": yield "reader view", f"{a}/article", 6, [], ("", "Show Reader", "")
    if chromium: yield "developer tools beside it", f"{a}/plain", 8, ["--auto-open-devtools-for-tabs"], None
    if browser == "firefox": yield "developer tools beside it", f"{a}/plain", 8, ["-devtools"], None
    yield "frames", f"{a}/frames", 6, [], None
    yield "prompt()", f"{a}/prompt", 9, [], None
    yield "a redirect", f"{a}/redirect", 9, [], None
# What changes as it goes is the point of these; of the others, where it ended.
MOVING = "a redirect", "prompt()"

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

def do(who, keys, item, address):
    """Does what a person would, to a page that is there."""
    if WINDOWS: said = ["powershell", "-NoProfile", "-File", str(HERE / "press.ps1"), who, keys, address]
    else: said = [str(ROOT / "build/record"), "press", who, item]
    r = subprocess.run(said, capture_output=True, text=True); print("    then", item, "-", r.stdout.strip(), r.stderr[:400]); time.sleep(2)

def main(args):
    browsers, only = args[:args.index("only")] if "only" in args else args, tuple(args[args.index("only") + 1:]) if "only" in args else ()
    a, b = pages.serve(); print(f"A is {a}, B is {b}")
    for browser in browsers:
        for what, url, seconds, extra, then in cases(browser, a, b):
            if only and not what.startswith(only): continue
            print(f"- {browser}, {what}: {url}", flush=True); who, end = start(browser, url, extra); name = f"{browser}-{what.replace(' ', '-').replace('()', '')}"
            try:
                time.sleep(0 if what in MOVING else 2); everything = what == "prompt()"
                lines = record(who, seconds, everything)
                if then: brief(lines[-1], False); do(who, *then); lines = record(who, 3, False)
                (OUT / f"{name}.jsonl").write_text("".join(json.dumps(l) + "\n" for l in lines), encoding="utf-8")
                for l in lines if what in MOVING else lines[-1:]: brief(l, everything)
            except Exception as e: print("    FAILED:", repr(e)[:400])
            finally:
                if not WINDOWS: picture(OUT / f"{name}.png")
                end()

if __name__ == "__main__": main(sys.argv[1:])
