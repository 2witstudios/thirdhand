"""Who brings Chrome to the front as it is opened behind another app? A probe for hosted Macs: it reads, and judges nothing.

  probe.py opening          Chrome opened as the checks do it, and with one thing left out or added each time
  probe.py hands PROGRAM    Chrome opened by the new hands, which are to give the front back
"""
import collections, json, os, pathlib, random, re, shutil, subprocess, sys, tempfile, threading, time
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent.parent; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/apps")]
import check, here
KEEP = ROOT / "build/front"; KEEP.mkdir(parents=True, exist_ok=True)
CHROME = "/Applications/Google Chrome.app"
FLAGS = ["--no-first-run", "--no-default-browser-check", "--use-mock-keychain", "--disable-sync"]
# How each is opened: hidden or not, what we do once its page is ready, and what else is so.
WAYS = {"as the checks do": (True, "unhide give"), "never touched after": (True, ""), "only unhidden": (True, "unhide"), "only given back": (True, "give"),
        "not hidden, never touched": (False, ""), "another Chrome is up": (True, "unhide give"), "a used profile": (True, "unhide give"), "an app with a window in front": (True, "unhide give")}
COUNT = {"as the checks do": 30}; OTHERS = 10

class Said:
    def __init__(self):
        self.rows = []; self.p = subprocess.Popen([ROOT / "build/front/watch"], stdout=subprocess.PIPE, text=True)
        threading.Thread(target=lambda: [self.rows.append(json.loads(l)) for l in self.p.stdout], daemon=True).start()
        while not self.rows: time.sleep(.01)

def short(app): return app.split(".app/")[0].rsplit("/", 1)[-1] + " " + app.rsplit(" ", 1)[-1]
def pid_of(profile): return next((int(l.split()[0]) for l in here.sh("ps", "-axo", "pid=,command=").stdout.splitlines() if profile in l and "/MacOS/Google Chrome " in l), None)
def up(hidden, profile, url="about:blank"): here.sh("open", "-g", *["-j"] * hidden, "-n", "-a", CHROME, "--args", f"--user-data-dir={profile}", *FLAGS, url)
def finder_first():
    """Each opening begins with Finder in front, as the checks' do on a machine that nobody touched."""
    here.bring(here.sh("pgrep", "-x", "Finder").stdout.split()[0]); time.sleep(.4)

def one(way, n, said):
    hidden, after = WAYS[way]; ours = []; finder_first(); other = form = None
    if way == "another Chrome is up":
        other = tempfile.mkdtemp(prefix="other-"); up(True, other); time.sleep(3); finder_first()
    if way == "an app with a window in front":
        here.sh("open", "-n", ROOT / "build/proof/ProofAppKit.app", "--args", "appkit", KEEP / "form.jsonl"); time.sleep(1.2)
        form = here.sh("pgrep", "-x", "ProofAppKit").stdout.split()[-1]; here.bring(form); time.sleep(.4)
    def note(what): ours.append((time.time(), what))
    def chrome_up(profile, url):
        if way == "a used profile": up(True, profile); time.sleep(3); here.sh("pkill", "-f", profile); time.sleep(1); finder_first()
        was = here.front_app().rsplit(" ", 1)[-1]; note("we open it"); up(hidden, profile, url); note("open has answered")
        def then():
            for do in after.split():
                note(f"we {do}"); here._app(pid_of(profile), "unhide") if do == "unhide" else here.bring(was); note(f"{do} has answered")
        return (lambda: pid_of(profile)), then
    here.chrome_up = chrome_up; app = check.App("web", patience=60); began = ours[0][0]
    time.sleep(max(0, began + 4.5 - time.time())); pid = int(app.id)
    moves = [(t, "in front: " + short(a)) for t, a in list(app.watch.moves) if t >= began - .01]; first = short([a for t, a in app.watch.moves if t <= began][-1])
    told = [(r["at"] / 1e6, "the page: " + r["what"]) for r in app.rows()]
    says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}{', hidden' * r['hidden']}, {r['age']:.2f} s old") for r in list(said.rows) if r["at"] >= began - .01 and r["what"] != "watching"]
    came = [t for t, a in moves if a.endswith(f" {pid}")]; front = sum((next((u for u, _ in moves if u > t), time.time()) - t) for t in came)
    app.close()
    if other: here.sh("pkill", "-f", other); time.sleep(.5); shutil.rmtree(other, ignore_errors=True)
    if form: here.sh("kill", form)
    # Who is it, if it came: the last thing any of us did before.
    before = [w for t, w in sorted(ours) if came and t <= came[0]]
    print(f"{'CAME ' if came else 'stays'} {way} {n}: {first} was in front" + (f"; Chrome came {came[0] - began:.2f} s after we opened it, for {front:.2f} s, after “{before[-1]}”" if came else ""), flush=True)
    if came:
        for t, w in sorted(ours + moves + told + says): print(f"         {t - began:6.3f}  {w}", flush=True)
    return {"way": way, "n": n, "began": began, "came": [t - began for t in came], "front": front, "pid": pid, "after": before[-1] if came else None, "rows": [(t - began, w) for t, w in sorted(ours + moves + told + says)]}

def system_log(runs):
    """What macOS wrote of it: a few openings in which Chrome came, and one in which it didn't."""
    picked = [r for r in runs if r["came"]]; seen = collections.Counter(); some = [r for r in picked if (seen.update([r["way"]]), seen[r["way"]] <= 2)[1]][:8] + [r for r in runs if not r["came"]][:1]
    for r in some:
        at = lambda t: time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(t))
        out = here.sh("sudo", "log", "show", "--info", "--debug", "--style", "compact", "--start", at(r["began"] - 1), "--end", at(r["began"] + 5), "--predicate",
                      'subsystem BEGINSWITH "com.apple.launchservices" OR process == "launchservicesd" OR subsystem == "com.apple.AppKit" OR subsystem == "com.apple.runningboard"').stdout
        (KEEP / f"system-{'came' if r['came'] else 'stays'}-{r['way'].replace(' ', '-').replace(',', '')}-{r['n']}.log").write_text(f"began {r['began']}, Chrome {r['pid']}\n" + out)

def opening():
    said = Said(); first = check.App("web", patience=90); print(f"Chrome's first start on this machine: ready after {first.opened['at'] / 1e6 - first.launched:.2f} s, in front meanwhile: {[short(a) for a in first.opening]}", flush=True); first.close()
    order = [(w, n) for w in WAYS for n in range(1, COUNT.get(w, OTHERS) + 1)]; random.Random(1).shuffle(order); runs = [one(w, n, said) for w, n in order]
    (KEEP / "openings.json").write_text(json.dumps(runs, indent=1)); print()
    for w in WAYS:
        mine = [r for r in runs if r["way"] == w]; came = [r for r in mine if r["came"]]
        print(f"{w}: came {len(came)} of {len(mine)}" + "".join(f"\n    after “{a}”: {k}" for a, k in collections.Counter(r["after"] for r in came).items()), flush=True)
    system_log(runs)

def hands(program):
    said = Said(); own = pathlib.Path.home() / "Library/Application Support/Google/Chrome"; all, table = [], []
    def quit(): here.sh("pkill", "-x", "Google Chrome"); time.sleep(1.5)
    kinds = ["the machine's first"] + ["new, cold", "new", "used before"] * 5
    for n, kind in enumerate(kinds, 1):
        # The hands take no arguments for it, so it is the machine's own Chrome: as new, or as someone's who uses it.
        # Cold: nothing of it is in memory any more, as after a restart. That is as near to a first start as can be had twice.
        quit()
        if kind != "used before": shutil.rmtree(own, ignore_errors=True)
        else: here.sh("open", "-g", "-j", "-a", CHROME, "--args", *FLAGS, "about:blank"); time.sleep(5); quit()
        if "cold" in kind: here.sh("sudo", "purge")
        finder_first(); watch = here.Watch().__enter__(); time.sleep(.3)
        out = subprocess.run([program, "--ignored"], capture_output=True, text=True, timeout=60, env={**os.environ, "THIRDHAND_TRACE": "1"}); watch.__exit__()
        if out.returncode: print(out.stdout[-1500:], out.stderr[-1500:]); sys.exit("the hands' program failed")
        [print(f"  TRACE  {l}", flush=True) for l in out.stderr.splitlines() if "started app" in l]
        ours = [(float(l.split(" ", 1)[0]), "hands: " + l.split(" ", 1)[1]) for l in out.stdout.splitlines() if l[:1].isdigit()]; began = ours[0][0]
        moves = [(t, "in front: " + short(a)) for t, a in watch.moves if t >= began]; end = ours[-1][0]
        stays = [(t, min(end, next((u for u, _ in moves if u > t), end)) - t) for t, a in moves if "Google Chrome" in a]
        says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}{', hidden' * r['hidden']}, {r['age']:.2f} s old") for r in list(said.rows) if began <= r["at"] <= end]
        last = short(watch.moves[-1][1]); given = "Google Chrome" not in last
        # macOS's own word that it has finished starting. The rule might hang on that, and not on a number of seconds.
        done = next((r["at"] - began for r in list(said.rows) if r["what"] == "launched" and r["app"] == "Google Chrome" and r["at"] >= began), None)
        print(f"{'given back' if stays and given else 'KEPT' if stays else 'stays'} {n}, {kind}: started by {f'{done:.2f} s' if done else 'no notice'}; " + ", ".join(f"came at {t - began:.2f} s for {s:.3f} s" for t, s in stays) + f"; at the end {last}", flush=True)
        for t, w in sorted(ours + moves + says): print(f"         {t - began:6.3f}  {w}", flush=True)
        all.append((bool(stays), given, max([s for _, s in stays], default=0))); table.append((kind, done, [t - began for t, _ in stays], given))
    quit(); came = [a for a in all if a[0]]; print(f"\nthe new hands: Chrome came {len(came)} of {len(all)}, was sent back {sum(a[1] for a in came)}, longest in front {max([a[2] for a in came], default=0):.3f} s")
    print("kind | finished starting | came forward | after it had finished | given back at the end; all from the moment the hands were asked")
    for kind, done, at, given in table: print(f"{kind} | {f'{done:.2f}' if done else '-'} | {', '.join(f'{t:.2f}' for t in at) or '-'} | {', '.join(f'{t - done:+.2f}' for t in at) if done and at else '-'} | {'yes' if given else 'NO'}{'  <- later than 3 s' * any(t > 3 for t in at)}")

def nobody():
    """The failed check came after one in which an app had the front and was ended there. So: the same, and then Chrome three times,
    by the checks' own helper as it is. Beside it the same with Finder brought forward first, and an app that was ended behind."""
    said, came, n = Said(), collections.Counter(), collections.Counter(); usual = here.chrome_up
    for turn in range(8):
        for ended, how in (("electron", "in front"), ("appkit", "in front"), ("electron", "in front, then Finder"), ("electron", "behind")):
            finder_first(); a = check.App(ended); moment = time.time()
            if how != "behind": here.bring(a.id); time.sleep(.5)
            had = short(here.front_app()); a.close(); time.sleep(.3)
            if "Finder" in how: finder_first()
            for k in (1, 2, 3):
                calls = []
                def chrome_up(profile, url):
                    calls.append((time.time(), "we open it")); pid, back = usual(profile, url)
                    def then(): calls.append((time.time(), "we unhide it and give the front back")); back(); calls.append((time.time(), "both have answered"))
                    return pid, then
                here.chrome_up = chrome_up; before = here.front_app(); c = check.App("web", patience=60); time.sleep(.5); began = calls[0][0]; key = f"{ended} ended {how}"
                n[key, k] += 1; came[key, k] += bool(c.opening)
                says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}{', hidden' * r['hidden']}, {r['age']:.2f} s old") for r in list(said.rows) if r["at"] >= began]
                rows = sorted(calls + says + [(t, "in front: " + short(x)) for t, x in c.watch.moves if t >= began] + [(r["at"] / 1e6, "the page: " + r["what"]) for r in c.rows()])
                print(f"{'CAME ' if c.opening else 'stays'} {key} (it had been: {had}), opening {k}: in front before: {before or 'nobody'}", flush=True)
                if c.opening or not turn: [print(f"         {t - began:6.3f}  {w}", flush=True) for t, w in rows]
                c.close()
    print()
    for key in dict.fromkeys(k for k, _ in n): print(f"{key}: Chrome came forward " + ", ".join(f"opening {k}: {came[key, k]} of {n[key, k]}" for k in (1, 2, 3)))

def typing(program):
    """Someone types in a window while the hands open their Chrome: used before, and cold. How long are they without the front, and how many keys go astray?"""
    said = Said(); table = []; page = KEEP / "page.html"; page.write_text("<title>Opened</title>Opened"); log = KEEP / "typed.jsonl"
    def quit(): here.sh("pkill", "-x", "Google Chrome"); time.sleep(1.5)
    here.sh("open", "-g", "-j", "-a", CHROME, "--args", *FLAGS, "about:blank"); time.sleep(6); quit()
    ways = ["once", "activate again", "SkyLight after 100 ms", "SkyLight again", "window later"]
    for turn in range(5):
        for way in ways[turn:] + ways[:turn]:
            quit(); log.unlink(missing_ok=True); here.sh("open", "-n", ROOT / "build/proof/ProofAppKit.app", "--args", "appkit", log); time.sleep(1.2)
            form = here.sh("pgrep", "-x", "ProofAppKit").stdout.split()[-1]; here.sh("sudo", "purge"); here.bring(form); time.sleep(.5)
            watch = here.Watch().__enter__(); time.sleep(.2)
            out = subprocess.run([program, "--ignored"], capture_output=True, text=True, timeout=60, env={**os.environ, "THIRDHAND_TRACE": "1", "WAY": way, "THEIRS": form, "PAGE": str(page)}); time.sleep(.3); watch.__exit__()
            rows = [json.loads(l) for l in log.read_text().splitlines()]; here.sh("kill", form)
            if out.returncode: print(out.stdout[-1500:], out.stderr[-1500:]); sys.exit("the hands' program failed")
            [print(f"  TRACE  {l}", flush=True) for l in out.stderr.splitlines() if "started app" in l]
            ours = [(float(l.split(" ", 1)[0]), "hands: " + l.split(" ", 1)[1]) for l in out.stdout.splitlines() if l[:1].isdigit()]; began, end = ours[0][0], ours[-1][0]
            sent = int(re.search(r"keys sent: (\d+)", ours[-1][1])[1]); got = max([len(r["value"]) for r in rows if r["what"] == "changed" and r["control"] == "Full name"], default=0)
            moves = [(t, "in front: " + short(a)) for t, a in watch.moves if t >= began]
            without = sum(max(0, min(end, next((u for u, _ in watch.moves if u > t), end)) - max(t, began)) for t, a in watch.moves if not a.endswith(f" {form}"))
            says = [(r["at"], f"macOS: {r['app']} {r['pid']} {r['what']}, {r['age']:.2f} s old") for r in list(said.rows) if began <= r["at"] <= end]
            done = next((t - began for t, w in says if "Google Chrome" in w and " launched" in w), None); came = next((t - began for t, w in moves if "Google Chrome" in w), None)
            back = next((t - began for t, w in moves if came is not None and t - began > came and w.endswith(f" {form}")), None); kept = not watch.moves[-1][1].endswith(f" {form}")
            late = [t - began for t, w in moves if "Google Chrome" in w and done is not None and t - began > done]
            if late: print(f"  AFTER THE NOTICE: Chrome came at {', '.join(f'{t:.2f}' for t in late)} s, the notice at {done:.2f} s", flush=True)
            row = (way, came, done, back, without, sent - got, kept); table.append(row)
            print(f"{'KEPT' if kept else 'back'} {way} {turn + 1}: " + words(row), flush=True)
            for t, w in sorted(ours + moves + says): print(f"         {t - began:6.3f}  {w}", flush=True)
    quit(); print("\nway | came | finished starting | back in front | without the front | keys astray | kept to the end")
    for row in sorted(table, key=lambda r: ways.index(r[0])): print(" | ".join([row[0], *(f"{x:.2f}" if x is not None else "-" for x in row[1:5]), str(row[5]), "YES" if row[6] else "no"]))

def words(row):
    _, came, done, back, without, astray, _ = row; at = lambda t: f"{t:.2f} s" if t is not None else "never"
    return f"Chrome came at {at(came)}, had finished starting at {at(done)}, theirs was back at {at(back)}; {without:.2f} s without the front, {astray} keys astray"

if __name__ == "__main__": {"opening": opening, "nobody": nobody}[sys.argv[1]]() if len(sys.argv) == 2 else {"hands": hands, "typing": typing}[sys.argv[1]](sys.argv[2])
