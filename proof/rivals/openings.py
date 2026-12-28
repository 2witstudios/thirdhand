"""What it costs the person that the new thirdhand opens an app's own list, counted over many openings while somebody writes.

  openings.py EACH FROM WRITER...    EACH choices with each kind of writer (1 to 5, `proof/witness/src/rhythm.rs`), from the FROMth on, so that parts made on
                                     several machines add up

Each choice is made in an app just started, after a field was written, which then has the focus: in run 52202600637 the person's keys were typed into it.
Every second one is followed by Save in the same call, the others by nothing. The person presses letters and Space, and more often than people do Return, Tab,
Copy and Paste: those do more where they don't belong. So the number of keys lost is as in life, and what they do is at its worst.

Told apart: the keys that never arrived, against the limit of 0.2 for an opening; those of them that got into the app, and whether that was still there at the
end or was saved; and whether the answer to the agent said anything of it. If one got into the app this ends with 1, however rare it was.
Keys pressed while the list is open aren't in the app's record, only what they brought about. Every choice is in build/rivals/openings.jsonl. Hosted Macs only.
"""
import collections, json, re, sys, time
from jobs import ABOUT, INPUT, theirs
from run import ROOT, App, Witness  # it also says where the test apps are
from drive import KEYS_ON_AVERAGE
from routes import ThirdhandNew

RAW = ROOT / "build/rivals/openings.jsonl"
SESSION = 12  # choices with one person, who writes without a break meanwhile
START = {"Full name": "", "Email": "ada@example.com", "Plan": "Free", "Newsletter": False, "New name": "", "Note": ""}; WANT = {**START, "Plan": "Enterprise"}
SAVED = {"name": "", "email": WANT["Email"], "plan": WANT["Plan"], "newsletter": False}
SHORT, WHOLE, BROKEN, NONE = "in a short pause", "in a whole pause", "and nothing chosen", "not opened"
SAYS_SO = r"of theirs|person's key|the person (typed|pressed)"  # what an answer has to have to count as telling of it. Every answer is kept, to be read again

def choose(tool, w, name, save):
    """One choice, and all the app was told from then on."""
    w.step("start the app"); app = App("appkit", witnessed=True)
    try:
        w.step("write in the app"); tool.once(app, ("type", "Email", WANT["Email"]))
        if not app.told("changed", WANT["Email"]): sys.exit(f"the field wasn't written: {app.rows()}")
        before = len(app.rows()); w.step(name); answer = tool.once(app, ("choose", "Plan", WANT["Plan"]), *[("click", "Save")] * save); chosen = bool(app.told("changed", WANT["Plan"], seconds=.5))
        time.sleep(.5); w.step("close the app"); rows = app.rows()[before:]
    finally: app.close()
    return {"save": save, "answer": answer, "chosen": chosen, "pause": SHORT if SHORT in answer else WHOLE if chosen else NONE, "record": rows}

def judged(r, report, name):
    """What the witness knows of it once the person has stopped, beside what the app was told."""
    r["openings"] = [o for o in report["openings"] if o["during"] == name]; never = [n for n in report["never_arrived"] if n["during"] == name]
    if r["openings"] and r["pause"] == NONE: r["pause"] = BROKEN
    r["keys"] = [n["what"] for n in never if n["what"].startswith(("key", "copy", "paste"))]; r["clicks"] = [n["what"] for n in never if n["what"].startswith(("down", "up"))]
    r["front"] = [b["ms"] for b in report["borrowed"] if b["what"] == "front" and b["during"] == name]
    found, right = theirs(r["record"], {**report, "never_arrived": never}), [("changed", "Plan", WANT["Plan"]), *[("saved", "Save", SAVED)] * r["save"]]
    # Whatever wasn't asked for, by any name. Putting a field right again shows that it wasn't.
    brought = [x for x in r["record"] if x["what"] not in ABOUT + INPUT]
    for row in right: brought = [x for i, x in enumerate(brought) if i != next((i for i, y in enumerate(brought) if (y["what"], y["control"], y["value"]) == row), None)]
    end = {**START, **{x["control"]: x["value"] for x in r["record"] if x["what"] == "changed"}}
    r["got in"] = [[x["what"], x["value"]] for x in found]; r["brought about"] = [[x["what"], x["control"], x["value"]] for x in brought]
    r["other input"] = [[x["what"], x["value"]] for x in r["record"] if x["what"] in INPUT and x not in found]
    r["stayed"] = {c: v for c, v in end.items() if v != WANT.get(c, "") and (c != "Plan" or r["chosen"])}; r["saved with it"] = any(x["what"] == "saved" and x["value"] != SAVED for x in r["record"])
    r["dirty"] = bool(found or brought); r["said"] = bool(re.search(SAYS_SO, r["answer"])); return r

def session(tool, writer, first, many):
    seed = writer * 1000 + first // SESSION; w = Witness(seed, writer, keys=99, all_keys=True)
    try:
        w.rounds.wait(120); rows = [{"writer": writer, "seed": seed, **choose(tool, w, f"choice {i}", (first + i) % 2 == 1)} for i in range(many)]; w.step("nothing"); report = w.end()
    finally: w.p.kill()
    kinds = collections.Counter(re.sub(r"^key \w$", "a letter", n["what"].split(" ")[0] if n["what"][:4] in ("copy", "past") else n["what"]) for n in report["never_arrived"])
    return [judged(r, report, f"choice {i}") for i, r in enumerate(rows)], {"seed": seed, "seconds": report["seconds"], "did": report["did"], "blind_ms": report["blind_ms"], "kinds": kinds,
            "elsewhere": [(n["during"], n["what"]) for n in report["never_arrived"] if not n["during"].startswith("choice")]}

def show(rows, sessions):
    opened = [r for r in rows if r["pause"] != NONE]; keys = sum(len(r["keys"]) for r in opened); groups = collections.OrderedDict()
    for who in (*sorted({r["writer"] for r in rows}), "all"):
        for pause in (WHOLE, SHORT, BROKEN, NONE):
            if rs := [r for r in rows if who in (r["writer"], "all") and r["pause"] == pause]: groups[who, pause] = rs
    print("\n| Writer | The list was opened | Times | Keys lost | For each | Times one was lost | Clicks lost | Something of theirs was in the app | It stayed | It was saved | The answer said so |\n|---|---|---|---|---|---|---|---|---|---|---|")
    for (who, pause), rs in groups.items():
        n = lambda k, of=rs: sum(bool(r[k]) for r in of); dirty = [r for r in rs if r["dirty"]]; k = sum(len(r["keys"]) for r in rs)
        print(f"| {who} | {pause} | {len(rs)} | {k} | {k / len(rs):.3f} | {n('keys')} | {sum(len(r['clicks']) for r in rs)} | {len(dirty)} | {n('stayed', dirty)} | {n('saved with it', dirty)} | {n('said', dirty)} of {len(dirty)} |")
    print(f"\n{'within' if keys <= KEYS_ON_AVERAGE * len(opened) else 'OVER'} the limit: {keys} keys in {len(opened)} choices that opened the list, {keys / max(len(opened), 1):.3f} for each; {KEYS_ON_AVERAGE} is allowed")
    print(f"without a Save after it {sum(not r['save'] for r in opened)} of them; something was in the app in {sum(r['dirty'] for r in opened if not r['save'])} of those, and in {sum(r['dirty'] for r in opened if r['save'])} of the others")
    print(f"never arrived, by kind: {dict(sum((s['kinds'] for s in sessions), collections.Counter()))}; in all they pressed {sum(s['did']['keys'] for s in sessions)} keys and {sum(s['did']['copies'] + s['did']['pastes'] for s in sessions)} times Copy or Paste")
    print(f"the witness saw {sum(len(r['openings']) for r in rows)} openings and the front lent {sum(len(r['front']) for r in rows)} times, and went without a look for {max(s['blind_ms'] for s in sessions)} ms at most")
    for s in sessions:
        if s["elsewhere"]: print(f"with seed {s['seed']}, while no list was wanted: {s['elsewhere'][:9]}")
    for r in rows:
        if r["dirty"] or r["other input"] or r["pause"] in (NONE, BROKEN): print(f"{'IN THE APP' if r['dirty'] else 'look'}: writer {r['writer']}, seed {r['seed']}, {r['pause']}, save {r['save']}, lost {r['keys']}, got in {r['got in']}, brought about {r['brought about']}, stayed {r['stayed']}, other input {r['other input']}. The answer: {r['answer'][:300]!r}")

def main(each, start, writers):
    RAW.parent.mkdir(parents=True, exist_ok=True); tool = ThirdhandNew(); rows, sessions = [], []
    try:
        for part in range(start, start + each, SESSION):  # the writers in turn, so that a run cut short has some of each
            for writer in writers:
                more, about = session(tool, writer, part, min(SESSION, start + each - part)); rows += more; sessions.append(about)
                with RAW.open("a", encoding="utf-8") as f: f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in more)
                print(f"writer {writer}, seed {about['seed']}: {len(more)} choices in {about['seconds']:.0f} s, {sum(len(r['keys']) for r in more)} keys lost, {[r['pause'] for r in more].count(NONE)} not opened, in the app {sum(r['dirty'] for r in more)} times", flush=True)
    finally: tool.close()
    show(rows, sessions); return any(r["dirty"] for r in rows)

if __name__ == "__main__": sys.exit(main(int(sys.argv[1]), int(sys.argv[2]), [int(w) for w in sys.argv[3:]]))
