"""What it costs the person that the new thirdhand opens an app's own list, counted over many openings while somebody writes.

  openings.py EACH WRITER...    so many choices with each kind of writer (1 to 5, `proof/witness/src/rhythm.rs`); each opens the list in an app just
                                started, after a field was written, which then has the focus: in run 52202600637 keys were typed into it

Two things are counted apart: how many of the person's keys and clicks never arrived, against the limit of 0.2 keys for an opening, and what
became of them. They may have been lost and nothing more. If one changed something in the list or the app, this ends with 1, however rare it was, and says
whether that was still there afterwards.
Every opening is in build/rivals/openings.jsonl. Hosted Macs only.
"""
import collections, json, pathlib, sys
from run import ROOT, App, Witness  # it also says where the test apps are
from drive import KEYS_ON_AVERAGE
from routes import ThirdhandNew

RAW = ROOT / "build/rivals/openings.jsonl"
SESSION = 10  # choices with one person, who then writes 1 to 2 minutes without a break
FIELD, WANT = ("Email", "ada@example.com"), "Enterprise"
INPUT = ("key", "mouse", "scroll")  # it came to the app's window. If it did something there, the app says that too
SHORT, WHOLE, BROKEN, NONE = "in a short pause", "in a whole pause", "and nothing chosen", "not opened"

def choose(tool, w, name):
    """One choice, and all the app was told that it shouldn't have been."""
    w.step("start the app"); app = App("appkit", witnessed=True)
    try:
        w.step("write in the app"); tool.once(app, ("type", *FIELD))
        if not app.told("changed", FIELD[1]): sys.exit(f"the field wasn't written: {app.rows()}")
        before = len(app.rows()); w.step(name); answer = tool.once(app, ("choose", "Plan", WANT)); chosen = bool(app.told("changed", WANT, seconds=.5)); w.step("close the app")
        told = [[r["what"], r["control"], r["value"]] for r in app.rows()[before:] if r["what"] not in ("ready", "front", "front lost")]
        right = ["changed", "Plan", WANT]; last = {c: v for what, c, v in told if what == "changed"}
        return {"answer": answer, "chosen": chosen, "pause": SHORT if "in a short pause" in answer else WHOLE if chosen else NONE, "reached": [t for t in told if t[0] in INPUT],
                "besides": [t for i, t in enumerate(told) if t[0] not in INPUT and (t != right or right in told[:i])],
                "stays": last.get("Plan", WANT) != WANT or last.get(FIELD[0], FIELD[1]) != FIELD[1]}
    finally: app.close()

def session(tool, writer, seed, many):
    """What each choice took is told by the witness once the person has stopped."""
    w = Witness(seed, writer, keys=99)
    try: rows = [{"writer": writer, "seed": seed, **choose(tool, w, f"choice {i}")} for i in range(many)]; w.step("nothing"); report = w.end()
    finally: w.p.kill()
    for i, r in enumerate(rows):
        r["openings"] = [o for o in report["openings"] if o["during"] == f"choice {i}"]
        if r["openings"] and r["pause"] == NONE: r["pause"] = BROKEN
        r["lost"] = [l["what"] for l in report["lost"] if l["during"] == f"choice {i}" and "allowed" not in l["what"]]
        r["keys"] = sum(o["keys"] for o in r["openings"]) + sum(l.startswith(("“key", "“copy", "“paste")) for l in r["lost"]); r["copies"] = sum(o["copies"] for o in r["openings"]) + sum(l.startswith("“copy") for l in r["lost"])
        r["clicks"] = sum(l.startswith(("“down", "“up")) for l in r["lost"])
    elsewhere = [l["what"] for l in report["lost"] if not l["during"].startswith("choice") and "allowed" not in l["what"]]
    return rows, {"seed": seed, "seconds": report["seconds"], "keys": report["did"]["keys"], "blind_ms": report["blind_ms"], "lost while no list was wanted": elsewhere}

def show(rows, sessions):
    opened = [r for r in rows if r["pause"] != NONE]; keys = sum(r["keys"] for r in opened)
    print("\n| Writer | The list was opened | Times | Keys lost | For each opening | Openings that lost one | Copies among them | Clicks lost | Something reached the app's window | Changed something | And it was still there |\n|---|---|---|---|---|---|---|---|---|---|")
    groups = collections.OrderedDict()
    for r in sorted(rows, key=lambda r: (r["writer"], r["pause"] != WHOLE, r["pause"] == NONE)): groups.setdefault((r["writer"], r["pause"]), []).append(r); groups.setdefault(("all", r["pause"]), []).append(r)
    for (writer, pause), rs in sorted(groups.items(), key=lambda g: g[0][0] == "all"):
        n = lambda k: sum(r[k] for r in rs); print(f"| {writer} | {pause} | {len(rs)} | {n('keys')} | {n('keys') / len(rs):.3f} | {sum(r['keys'] > 0 for r in rs)} | {n('copies')} | {n('clicks')} | {sum(bool(r['reached']) for r in rs)} | {sum(bool(r['besides']) for r in rs)} | {n('stays')} |")
    print(f"\n{'within' if keys <= KEYS_ON_AVERAGE * len(opened) else 'OVER'} the limit: {keys} keys in {len(opened)} openings, {keys / max(len(opened), 1):.3f} for each; {KEYS_ON_AVERAGE} is allowed")
    print(f"the witness saw {sum(len(r['openings']) for r in rows)} openings, and went without a look for {max(s['blind_ms'] for s in sessions)} ms at most")
    for s in sessions:
        if s["lost while no list was wanted"]: print(f"with seed {s['seed']}, while no list was wanted: {s['lost while no list was wanted'][:9]}")
    for r in rows:
        if r["besides"] or not r["chosen"]: print(f"{'CHANGED SOMETHING' if r['besides'] else 'not chosen'}: writer {r['writer']}, seed {r['seed']}, keys lost {r['keys']}, the app was told besides {r['besides']}. The answer: {r['answer'][:400]}")

def main(each, writers):
    RAW.parent.mkdir(parents=True, exist_ok=True); tool = ThirdhandNew(); rows, sessions = [], []
    try:
        for part in range(0, each, SESSION):  # the writers in turn, so that a run cut short has some of each
            for writer in writers:
                more, about = session(tool, writer, writer * 1000 + part // SESSION, min(SESSION, each - part)); rows += more; sessions.append(about)
                with RAW.open("a", encoding="utf-8") as f: f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in more)
                print(f"writer {writer}, seed {about['seed']}: {len(more)} choices in {about['seconds']:.0f} s, {sum(r['keys'] for r in more)} keys lost, {[r['pause'] for r in more].count(NONE)} not opened, {sum(bool(r['besides']) for r in more)} changed something", flush=True)
    finally: tool.close()
    show(rows, sessions); return any(r["besides"] for r in rows)

if __name__ == "__main__": sys.exit(main(int(sys.argv[1]), [int(w) for w in sys.argv[2:]]))
