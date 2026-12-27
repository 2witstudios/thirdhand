"""Ways to choose in a pop-up behind someone who types: what each takes from them, and how it breaks. Hosted Macs only.
  popups.py facts | trials APP... | ways APP WAY... | breaks"""
import json, os, pathlib, statistics, subprocess, sys, time
ROOT = pathlib.Path(__file__).resolve().parents[2]; sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "proof/apps"), str(ROOT / "proof/witness")]
from here import KEPT, OUT, sh; from check import App; from drive import Witness
TOOL = ROOT / "build/popup"; TIMES = int(os.environ.get("TIMES", 30))
def lines(*a):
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

def risks(*kinds):
    for kind in kinds:
        print(f"- {kind}")
        for l in lines("risks", kind): print("  ", json.dumps(l, ensure_ascii=False), flush=True)

def dies(name):
    """We are killed as each phase begins, with two windows of theirs over the app's. What isn't right without the helper shows what it is for."""
    for phase in ("open", "read", "shut", "raised", "pressed"):
        for helped in ("", "helped"):
            app = App(name, witnessed=True); one("tidy"); q, _ = field("plain", "-other"); p, at = field("plain"); before = one("state", app.id); sh(TOOL, "keys", "a"); time.sleep(.3); reached = at.read_text() == "a"
            try:
                end = one("die", app.id, phase, *filter(None, [helped])); time.sleep(.5); after = one("state", app.id)
                sh(TOOL, "keys", "bcd"); time.sleep(.4); typed = at.read_text()
                valid = bool(reached and end and end.get("menu seen") and len(before["over it"]) >= 2)
                print(f"- {name}, killed as “{phase}” begins, {helped or 'no helper'}: " + (f"menu {'STILL OPEN' if after['menu open'] else 'shut'}; their windows {'in order' if after['over it'] == before['over it'] else 'NOT in order'}; "
                      f"typed abcd, a before and bcd after, and they got {typed!r}; it shows {after['shows']}, was {before['shows']}" if valid else f"DOESN'T COUNT: a key arrived before {reached}, {end}, {before}"), flush=True)
            finally: p.kill(); q.kill(); app.close()

def lasting(*kinds):
    for kind in kinds:
        print(f"- {kind}")
        for l in lines("lasting", kind): print("  ", json.dumps(l, ensure_ascii=False), flush=True)

def held(*names):
    for name in names:
        all = []
        for fresh in range(6):  # the first opening of an app may take longer than its later ones
            app = App(name, witnessed=True); one("tidy"); p, at = field("plain")
            try:
                for l in lines("held", app.id, 5, at): all.append(l); print("  ", name, fresh, json.dumps(l), flush=True)
            finally: p.kill(); app.close()
        good = [l for l in all if l.get("seen") and l["lost"] and l["in one run"]]
        def of(what, rows): v = sorted(rows); print(f"- {name}, {what}: {len(v)} openings, median {statistics.median(v):.0f}, slowest 5% {v[int(len(v) * .95)]}, longest {v[-1]} ms" if v else f"- {name}, {what}: none")
        for which, rows in (("first opening", [l for l in good if l["opening"] == 0]), ("later ones", [l for l in good if l["opening"]])):
            of(f"{which}, press to visible", [l["visible"] for l in rows]); of(f"{which}, visible to gone", [l["gone"] - l["visible"] for l in rows])
            of(f"{which}, press to first key lost", [l["first lost"] for l in rows]); of(f"{which}, gone to last key lost", [l["last lost"] - l["gone"] for l in rows]); of(f"{which}, keyboard held", [l["last lost"] - l["first lost"] + 12 for l in rows])
        print(f"- {name}: {len(good)} of {len(all)} openings lost one unbroken run of keys", flush=True)

def late():
    """How late another process knows of a key, and what it then says of how long ago it was."""
    p, _ = field("plain"); ways = {}
    for w in ("plain", "app", "event"): ways[w] = subprocess.Popen([str(TOOL), "known", w], stdout=open(OUT / f"known-{w}.txt", "w"))
    time.sleep(2); sent = [l["sent"] for l in lines("tap", 40)]; time.sleep(1.5)
    for w, q in ways.items():
        q.kill(); rows = [json.loads(l) for l in (OUT / f"known-{w}.txt").read_text().splitlines() if l.endswith("}")]
        for what in ("counter", "since"):
            at = [next((r[what] - s for r in rows if what in r and r[what] > s - 30), 9999) for s in sent]; v = sorted(at)
            wrong = sorted(abs(r["says"] - (r["since"] - max((s for s in sent if s < r["since"] + 30), default=0))) for r in rows if what == "since" and what in r)
            print(f"- asked by {w}, {what}: known after median {statistics.median(v):.0f}, slowest 5% {v[int(len(v) * .95)]:.0f}, longest {v[-1]:.0f} ms" + (f"; then wrong about when by at most {wrong[-1]:.0f} ms" if wrong else ""), flush=True)
    p.kill()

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
        print("  ", one("tidy")); w = Witness(1); at = len(app.rows()); began, done, wrong, misled, notes, covers, gaps = time.time(), [], [], 0, [], [], []
        for l in tool:
            if "next" in l:
                w.step(f"{way} {l['next']}")
                if l["next"] == 5: picture = subprocess.Popen(["sh", "-c", f"sleep .35; screencapture -x {KEPT / f'{name}-{way}.png'}"])
            elif "did" in l:
                end = time.time() + 1; told = way.startswith(("glimpse", "died"))  # the record is read on from where the last choice ended
                while l["ok"] and not told and time.time() < end: told = any(r["what"] == "changed" and r["value"] == l["option"] for r in app.rows()[at:]); told or time.sleep(.02)
                at = len(app.rows())
                done.append((l["ok"] and told, l["ms"], l["waited"])); misled += l["believes"]; notes.append(l["note"]); covers.append(l["cover"]); gaps.append(l["gap"])
                w.step("between")
                if not (l["ok"] and told): wrong.append({**l, "told": told})
            else: print("  ", l)
        while not w.rounds.is_set(): time.sleep(.1)
        r = w.end(); reports.kill(); lost = r["lost"]; ms = sorted(d[1] for d in done) or [0]
        count = lambda f: sum(map(f, lost)); never = lambda *k: count(lambda l: l["what"].startswith(tuple("“" + x for x in k)) and "never arrived" in l["what"])
        over = [b for b in r["borrowed"] if b["what"] == "window"]; front = [b for b in r["borrowed"] if b["what"] == "front"]; keyboard = [b for b in r["borrowed"] if b["what"] == "keyboard"]
        two = [c for c in covers if c["windows"] == 2]; mid = lambda v: f"{statistics.median(v):.0f}, at most {max(v)}" if v else "none"
        print(f"- {name} {way}, their two windows: over the app's at the start of {len(two)} of {len(covers)}, and in the same order after {sum(c['in order after'] for c in two)} of those; "
              f"the front one covered {mid([c['front'] for c in covers if c['front'] >= 0])} ms, the other {mid([m for c in two for m in c['others']])} ms; a menu open {mid([c['menu'] for c in covers])} ms; the gap {statistics.median(gaps):.2f} ms, slowest 5% {sorted(gaps)[int(len(gaps) * .95)]:.2f}")
        print(f"- {name} {way}: {sum(d[0] for d in done)} of {len(done)} chosen; {ms[len(ms) // 2]} ms, slowest 5% {ms[int(len(ms) * .95)]} ms, waited {statistics.mean(d[2] for d in done) if done else 0:.0f} ms on average\n"
              f"    keys {r['did']['keys']}: {never('key', 'copy', 'paste')} lost, {count(lambda l: 'which they didn' in l['what'])} out of order or not theirs, slowest {r['slowest_ms']} ms; {never('down', 'up')} halves of clicks lost\n"
              f"    a window over theirs {len(over)} times, {sum(b['ms'] for b in over)} ms of {r['seconds'] * 1000:.0f}; in front {len(front)} times, {sum(b['ms'] for b in front)} ms; their window lost the keyboard {len(keyboard)} times more, {sum(b['ms'] for b in keyboard)} ms\n"
              f"    believed it was active after {misled} of them; {notes[::10]}\n    macOS reported: {[l.split(' ', 1)[1] for l in log.read_text().splitlines() if int(l.split()[0]) > began * 1e6][:12]}", flush=True)
        for x in wrong[:4]: print("    wrong:", json.dumps(x, ensure_ascii=False))
        for b in over[:4] + front[:4]: print("    ", b)
        for l in lost[:6]: print("     lost:", l["at_ms"], l["during"], l["what"])
        (OUT / f"kept-{name}-{way}.json").write_text(json.dumps(r)); app.close()

def field(kind, which=""):
    at = OUT / f"field-{kind}{which}.txt"; at.unlink(missing_ok=True); p = subprocess.Popen([str(TOOL), "field", kind, str(at)])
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

if __name__ == "__main__": {"held": held, "late": late, "facts": facts, "lasting": lasting, "risks": risks, "dies": dies, "trials": trials, "ways": ways, "breaks": breaks}[sys.argv[1]](*sys.argv[2:])
