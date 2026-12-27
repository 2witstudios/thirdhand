"""Ways to choose in a pop-up behind someone who types: what each takes from them, and how it breaks. Hosted Macs only.
  popups.py facts | ways APP WAY... | breaks"""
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

def ways(name, *which):
    for way in which:
        app = App(name, witnessed=True); log = OUT / "reports.txt"; reports = subprocess.Popen([str(TOOL), "reports", str(log)]); time.sleep(.5)
        tool = lines(way, app.id, TIMES); ready = next(tool)
        if "ready" not in ready: print(f"- {name} {way}: {ready}"); reports.kill(); app.close(); continue
        print("  ", one("tidy")); w = Witness(1); began, done, wrong = time.time(), [], []
        for l in tool:
            if "next" in l:
                w.step(f"{way} {l['next']}"); at = len(app.rows())
                if l["next"] == 5: picture = subprocess.Popen(["sh", "-c", f"sleep .35; screencapture -x {KEPT / f'{name}-{way}.png'}"])
            elif "did" in l:
                told = any(r["what"] == "changed" and r["value"] == l["option"] for r in app.rows()[at:]); done.append((l["ok"] and told, l["ms"], l["waited"]))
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
              f"    macOS reported: {[l.split(' ', 1)[1] for l in log.read_text().splitlines() if int(l.split()[0]) > began * 1e6][:12]}", flush=True)
        for x in wrong[:4]: print("    wrong:", json.dumps(x, ensure_ascii=False))
        for b in over[:4] + front[:4]: print("    ", b)
        for l in lost[:6]: print("     lost:", l["at_ms"], l["during"], l["what"])
        (OUT / f"kept-{name}-{way}.json").write_text(json.dumps(r)); app.close()

def field(kind):
    at = OUT / f"field-{kind}.txt"; at.unlink(missing_ok=True); p = subprocess.Popen([str(TOOL), "field", kind, str(at)])
    while not at.exists(): time.sleep(.05)
    time.sleep(.6); return p, at

def breaks():
    """Someone types into a field while a tap goes wrong."""
    for how, kind in [(h, "plain") for h in ("killed-hold", "killed-pass", "slow-hold", "slow-pass")]:
        app = App("appkit", witnessed=True); p, at = field(kind); run = subprocess.Popen([str(TOOL), how, app.id], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); run.stdout.readline(); run.stdin.write("go\n"); run.stdin.flush()
        time.sleep(.3); sh(TOOL, "keys", "abcdefghijklmnopqrstuvwxyz"); rest, _ = run.communicate(timeout=30); time.sleep(.5); during = at.read_text()
        sh(TOOL, "keys", "xyz"); time.sleep(.3)
        print(f"- {how}: typed a to z, the field has {during!r}, and after xyz {at.read_text()!r}; {rest.strip()}", flush=True); p.kill(); app.close()
    for way in ("open", "hold", "pass"):
        app = App("appkit", witnessed=True); p, at = field("plain"); sh(TOOL, "down", "^"); sh(TOOL, "down", "q")
        run = subprocess.Popen([str(TOOL), way, app.id, "1"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); run.stdout.readline(); run.stdin.write("go\n"); run.stdin.flush(); time.sleep(.15); sh(TOOL, "up", "q"); sh(TOOL, "up", "^"); run.wait(); time.sleep(.3)
        held = one("flags"); sh(TOOL, "keys", "xyz"); time.sleep(.3)
        print(f"- shift and q held as {way} begins, let go meanwhile: the field has {at.read_text()!r}, wants 'qxyz' or 'Qxyz'; {held}", flush=True); p.kill(); app.close()
        app = App("appkit", witnessed=True); p, at = field("secure"); flags = one("flags"); run = subprocess.Popen([str(TOOL), way, app.id, "1"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); run.stdout.readline(); run.stdin.write("go\n"); run.stdin.flush()
        sh(TOOL, "keys", "abcdefghij"); out = run.communicate()[0].splitlines(); time.sleep(.3)
        print(f"- a password field, {way}: typed a to j, the field has {at.read_text()!r}; {flags}; {out[-1:]}", flush=True); p.kill(); app.close()
    # An app told that it is active, by someone who then ended.
    app = App("appkit", witnessed=True); p, at = field("plain"); state = lambda: (one("active", app.id), "the person's app", one("active", p.pid))
    print("- told and left:", one("believe", app.id), *state()); sh("screencapture", "-x", str(KEPT / "believing.png")); sh(TOOL, "keys", "bcd"); time.sleep(2)
    print(f"    2 s later {state()}, the field has {at.read_text()!r}; the app was told {[r['what'] for r in app.rows() if r['what'].startswith(('front', 'key'))]}")
    q, _ = field("secure"); print(f"    the person went to another app: {state()}"); q.kill()
    sh(TOOL, "disbelieve", app.id); time.sleep(.3); print(f"    told by the next one that it isn't: {state()}")
    sh(TOOL, "keys", "bcd"); time.sleep(.3); print(f"    the field has {at.read_text()!r}", flush=True); p.kill(); app.close()

if __name__ == "__main__": {"facts": facts, "ways": ways, "breaks": breaks}[sys.argv[1]](*sys.argv[2:])
