"""Ways to choose in a pop-up behind someone who types: what each takes from them, and how it breaks. Hosted Macs only.
  popups.py facts | trials APP... | ways APP WAY... | breaks"""
import json, os, pathlib, statistics, subprocess, sys, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/apps"), str(ROOT / "proof/witness")]
from here import KEPT, OUT, sh; from check import App; from drive import Witness
TOOL = ROOT / "build/popup"; TIMES = 30
def lines(*a, seconds=240):
    p = subprocess.Popen([str(x) for x in (TOOL, *a)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    for l in p.stdout:
        yield json.loads(l)
        if l.startswith('{"ready"'): p.stdin.write("go\n"); p.stdin.flush()
    p.wait()
one = lambda *a: next(lines(*a), None)

def facts():
    for name in ("appkit", "web", "electron", "swiftui"):
        app = App(name, witnessed=True)
        try:
            print(f"- {name}")
            for l in lines("facts", app.id): print("  ", json.dumps(l, ensure_ascii=False))
            print("   its own record:", [r["value"] for r in app.rows() if r["what"] == "changed"], flush=True)
        finally: app.close()

def lasting(*kinds):
    for kind in kinds:
        print(f"- {kind}")
        for l in lines("lasting", kind): print("  ", json.dumps(l, ensure_ascii=False), flush=True)

def trials(*names):
    for name in names:
        app = App(name, witnessed=True); one("tidy"); p, _ = field("plain"); print(f"- {name}")
        for l in lines("trial", app.id): print("  ", json.dumps(l, ensure_ascii=False), flush=True)
        print("   its own record:", [r["value"] for r in app.rows() if r["what"] == "changed"], flush=True); p.kill(); app.close()

def ways(name, *which):
    for way in which:
        app = App(name, witnessed=True); log = OUT / "reports.txt"; reports = subprocess.Popen([str(TOOL), "reports", str(log)]); time.sleep(.5)
        tool = lines(way, app.id, TIMES); ready = next(tool)
        if "ready" not in ready: print(f"- {name} {way}: {ready}"); reports.kill(); app.close(); continue
        print("  ", one("tidy")); w = Witness(1); at = len(app.rows()); began, done, wrong, misled, notes = time.time(), [], [], 0, []
        for l in tool:
            if "next" in l:
                w.step(f"{way} {l['next']}")
                if l["next"] == 5: picture = subprocess.Popen(["sh", "-c", f"sleep .35; screencapture -x {KEPT / f'{name}-{way}.png'}"])
            elif "did" in l:
                end = time.time() + 1; told = way.startswith(("glimpse", "died"))  # the record is read on from where the last choice ended
                while l["ok"] and not told and time.time() < end: told = any(r["what"] == "changed" and r["value"] == l["option"] for r in app.rows()[at:]); told or time.sleep(.02)
                at = len(app.rows())
                done.append((l["ok"] and told, l["ms"], l["waited"])); misled += l["believes"]; notes.append(l["note"])
                w.step("between")
                if not (l["ok"] and told): wrong.append({**l, "told": told})
            else: print("  ", l)
        while not w.rounds.is_set(): time.sleep(.1)
        r = w.end(); reports.kill(); lost = r["lost"]; ms = sorted(d[1] for d in done) or [0]
        count = lambda f: sum(map(f, lost)); never = lambda *k: count(lambda l: l["what"].startswith(tuple("“" + x for x in k)) and "never arrived" in l["what"])
        over = [b for b in r["borrowed"] if b["what"] == "window"]; front = [b for b in r["borrowed"] if b["what"] == "front"]; keyboard = [b for b in r["borrowed"] if b["what"] == "keyboard"]
        print(f"- {name} {way}: {sum(d[0] for d in done)} of {len(done)} chosen; {ms[len(ms) // 2]} ms, slowest 5% {ms[int(len(ms) * .95)]} ms, waited {statistics.mean(d[2] for d in done) if done else 0:.0f} ms on average\n"
              f"    keys {r['did']['keys']}: {never('key', 'copy', 'paste')} lost, {count(lambda l: 'which they didn' in l['what'])} out of order or not theirs, slowest {r['slowest_ms']} ms; {never('down', 'up')} halves of clicks lost\n"
              f"    a window over theirs {len(over)} times, {sum(b['ms'] for b in over)} ms of {r['seconds'] * 1000:.0f}; in front {len(front)} times, {sum(b['ms'] for b in front)} ms; their window lost the keyboard {len(keyboard)} times more, {sum(b['ms'] for b in keyboard)} ms\n"
              f"    believed it was active after {misled} of them; {notes[::10]}\n    macOS reported: {[l.split(' ', 1)[1] for l in log.read_text().splitlines() if int(l.split()[0]) > began * 1e6][:12]}", flush=True)
        for x in wrong[:4]: print("    wrong:", json.dumps(x, ensure_ascii=False))
        for b in over[:4] + front[:4]: print("    ", b)
        for l in lost[:6]: print("     lost:", l["at_ms"], l["during"], l["what"])
        (OUT / f"kept-{name}-{way}.json").write_text(json.dumps(r)); app.close()

def field(kind):
    at = OUT / f"field-{kind}.txt"; at.unlink(missing_ok=True); p = subprocess.Popen([str(TOOL), "field", kind, str(at)])
    while not at.exists(): time.sleep(.05)
    time.sleep(.6); return p, at

def breaks(*which):
    """We end in the middle, while someone types into a field."""
    for how, helped in [("leave-front", ""), ("leave-menu", ""), ("leave-menu", "guard"), ("leave-asked", ""), ("leave-misled", ""), ("leave-misled", "guard")]:
        if which and how not in which: continue
        app = App("appkit", witnessed=True); one("tidy"); p, at = field("plain"); state = lambda: one("state", app.id)
        print(f"- {how} {helped}: at the end {one(how, app.id, *filter(None, [helped]))}"); time.sleep(.3); print(f"    0.3 s later {state()}"); sh(TOOL, "keys", "bcd"); time.sleep(1.5)
        sh("screencapture", "-x", str(KEPT / f"{how}{helped}.png")); print(f"    the person typed bcd, the field has {at.read_text()!r}; {state()}")
        sh("open", "-a", "TextEdit"); time.sleep(1.5); print(f"    they went to another app: {state()}"); sh("pkill", "-x", "TextEdit")
        print(f"    the next one to start: {one('right', app.id)}; {state()}", flush=True); p.kill(); app.close()

if __name__ == "__main__": {"facts": facts, "lasting": lasting, "trials": trials, "ways": ways, "breaks": breaks}[sys.argv[1]](*sys.argv[2:])
