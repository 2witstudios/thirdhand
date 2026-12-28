"""What it costs the person that thirdhand takes the front for a moment, counted over many times while somebody writes: on a Mac to open an app's own list, and on Windows, where lists
open from behind, for a step `front` with a click after it, and for a key that the agent presses.

  openings.py EACH FROM WRITERS PROGRAM...    EACH of them by each PROGRAM (thirdhand, the prototype; thirdhand-new) with each kind of writer (as 12345, see
                                              `proof/witness/src/rhythm.rs`), from the FROMth on, so that parts made on several machines add up. Both in nines: that many are made with one person

Each is made in an app just started (called a choice below, on both systems), after a field was written, which then has the focus: in run 52202600637 the person's keys were typed into it.
Every second one is followed by Save in the same call, the others by nothing. The person presses letters and Space, and more often than people do Return, Tab,
Copy and Paste: those do more where they don't belong. So the number of keys lost is as in life, and what they do is at its worst.

The programs take turns, with the same persons. Told apart: whether the app had the front for it or the list was opened from behind, in a whole pause or a short one
(each program's own: the answer says it); the keys that never arrived, against the limit, 0.2 for an opening on a Mac and none on Windows; those of them that got into the app, and whether that was still there at the
end or was saved; and whether the answer to the agent said anything of it. And for each kind of key, what became of it.
If one got into the app with the new thirdhand this ends with 1, however rare it was. Of the prototype, that nothing is built on any more, it is only told.
Keys pressed while the list is open aren't in the app's record, only what they brought about. Every choice is in build/rivals/openings.jsonl. Hosted machines only.
"""
import collections, json, re, sys, time
from jobs import ABOUT, INPUT, SOON, theirs
from run import HOSTED, ROOT, WINDOWS, App, Witness, here  # it also says where the test apps are
from drive import KEYS_ON_AVERAGE
from routes import TOOLS

RAW = ROOT / "build/rivals/openings.jsonl"
SESSION = 9  # choices with one person, who writes without a break meanwhile
START = {"Full name": "", "Email": "ada@example.com", "Plan": "Free", "Newsletter": False, "New name": "", "Note": ""}
LIST, CLICK, KEY = "its own list", "a step in front, then a click", "a key of the agent's"
ACTS = {  # name: (the steps, what the app says once it is done, as (what, control, value)). They take turns
    LIST: ([("choose", "Plan", "Enterprise")], ("changed", "Plan", "Enterprise")), CLICK: ([("front", ""), ("click", "Newsletter")], ("changed", "Newsletter", True)), KEY: ([("press", "ctrl+end")], ("key", "", "End"))}
MINE = (CLICK, KEY) if WINDOWS else (LIST,); APP = "winforms" if WINDOWS else "appkit"
OURS = ("End", "ControlKey")  # what the app logs of that key

def wanted(act):
    """What the app's controls hold in the end, and what a Save after it saves."""
    what, control, value = ACTS[act][1]; want = {**START, **({control: value} if what == "changed" else {})}
    return want, {"name": "", "email": want["Email"], "plan": want["Plan"], "newsletter": want["Newsletter"]}
SHORT, WHOLE, BROKEN, NONE = "in a short pause", "in a whole pause", "but not done", "not done"
SAYS_SHORT = r"in a short pause|took a short one"
SAYS_SO = r"of theirs|person's key|key of the person's|the person (typed|pressed)"  # what an answer has to have to count as telling of it. Every answer is kept, to be read again

def choose(tool, w, name, save, act):
    """One choice, and all the app was told from then on."""
    w.step("start the app"); app = App(APP, witnessed=True); steps, (what, control, value) = ACTS[act]
    try:
        w.step("write in the app"); tool.once(app, ("type", "Email", START["Email"]))
        if not app.told("changed", START["Email"]): sys.exit(f"the field wasn't written: {app.rows()}")
        before = len(app.rows()); w.step(name); answer = tool.once(app, *steps, *[("click", "Save")] * save); chosen = bool(app.told(what, value, seconds=.5))
        time.sleep(.5); w.step("close the app"); rows = app.rows()[before:]
    finally: app.close()
    return {"act": act, "save": save, "answer": answer, "trace": tool.trace(), "chosen": chosen, "pause": SHORT if re.search(SAYS_SHORT, answer) else WHOLE if chosen else NONE, "record": rows}

def kind(what):
    """Of a key as the witness names it."""
    first, _, rest = what.partition(" "); return {"copy": "Copy", "paste": "Paste"}.get(first) or {" ": "Space", "Return": "Return", "Tab": "Tab"}.get(rest, "a letter")

def one_by_one(r, began, never, brought, want):
    """What became of each key that was lost. What the app did is put down to the last one before it, if that was soon before."""
    keys = [{"key": n["what"], "kind": kind(n["what"]), "at": began + n["at_ms"] * 1000, "got in": bool(theirs(r["record"], {"began": began, "never_arrived": [n]})), "did": []} for n in never if n["what"].startswith(("key", "copy", "paste"))]
    for x in brought:
        before = [k for k in keys if -SOON / 10 <= x["at"] - k["at"] <= SOON]
        if before and (x["what"] != "changed" or x["value"] != want.get(x["control"])): before[-1]["did"].append([x["what"], x["control"], x["value"]])
    return keys

def judged(r, report, name):
    """What the witness knows of it once the person has stopped, beside what the app was told."""
    want, saved = wanted(r["act"]); r["openings"] = [o for o in report["openings"] if o["during"] == name]; never = [n for n in report["never_arrived"] if n["during"] == name]
    r["keys"] = [n["what"] for n in never if n["what"].startswith(("key", "copy", "paste"))]; r["clicks"] = [n["what"] for n in never if n["what"].startswith(("down", "up"))]
    # One opening of several in a choice may have been in front: then the choice was.
    r["front"] = [b["ms"] for b in report["borrowed"] if b["what"] == "front" and b["during"] == name]; 
    if (r["openings"] or r["front"]) and r["pause"] == NONE: r["pause"] = BROKEN
    r["how"] = "-" if r["pause"] == NONE else "in front" if r["front"] else "from behind"
    found, right = theirs(r["record"], {**report, "never_arrived": never}), [ACTS[r["act"]][1], *[("saved", "Save", saved)] * r["save"]]
    # Whatever wasn't asked for, by any name. Putting a field right again shows that it wasn't.
    brought = [x for x in r["record"] if x["what"] not in ABOUT + INPUT]
    for row in right: brought = [x for i, x in enumerate(brought) if i != next((i for i, y in enumerate(brought) if (y["what"], y["control"], y["value"]) == row), None)]
    end = {**START, **{x["control"]: x["value"] for x in r["record"] if x["what"] == "changed"}}
    r["got in"] = [[x["what"], x["value"]] for x in found]; r["brought about"] = [[x["what"], x["control"], x["value"]] for x in brought]
    r["other input"] = [[x["what"], x["value"]] for x in r["record"] if x["what"] in INPUT and x not in found and not (r["act"] == KEY and x["value"] in OURS)]
    r["each key"] = one_by_one(r, report["began"], never, brought, want)
    r["stayed"] = {c: v for c, v in end.items() if v != want.get(c, "") and (c != ACTS[r["act"]][1][1] or r["chosen"])}; r["saved with it"] = any(x["what"] == "saved" and x["value"] != saved for x in r["record"])
    r["dirty"] = bool(found or brought); r["said"] = bool(re.search(SAYS_SO, r["answer"])); return r

def session(program, writer, first, many):
    tool = TOOLS[program](); seed = writer * 1000 + first // SESSION; w = Witness(seed, writer, keys=99, all_keys=True)
    try:
        w.rounds.wait(120); rows = [{"tool": tool.name, "writer": writer, "seed": seed, **choose(tool, w, f"choice {i}", (first + i) % 2 == 1, MINE[(first + i) // 2 % len(MINE)])} for i in range(many)]; w.step("nothing"); report = w.end()
    finally: w.p.kill(); tool.close()
    kinds = collections.Counter(re.sub(r"^key \w$", "a letter", n["what"].split(" ")[0] if n["what"][:4] in ("copy", "past") else n["what"]) for n in report["never_arrived"])
    return [judged(r, report, f"choice {i}") for i, r in enumerate(rows)], {"tool": tool.name, "seed": seed, "seconds": report["seconds"], "did": report["did"], "blind_ms": report["blind_ms"], "kinds": kinds,
            "elsewhere": [(n["during"], n["what"]) for n in report["never_arrived"] if not n["during"].startswith("choice")]}

def show(rows, sessions):
    tools = list(dict.fromkeys(r["tool"] for r in rows)); groups = {(tool, act, how, pause): rs for tool in tools for act in MINE for how in ("from behind", "in front", "-") for pause in (WHOLE, SHORT, BROKEN, NONE)
                                                                  if (rs := [r for r in rows if (r["tool"], r["act"], r["how"], r["pause"]) == (tool, act, how, pause)])}
    print("\n| Program | For | Done | In what pause | Choices | Keys lost | For each | Choices that lost one | Clicks lost | Something of theirs was in the app | It stayed | It was saved | The answer said so |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for (tool, act, how, pause), rs in groups.items():
        n = lambda k, of=rs: sum(bool(r[k]) for r in of); dirty = [r for r in rs if r["dirty"]]; k = sum(len(r["keys"]) for r in rs)
        print(f"| {tool} | {act} | {how} | {pause} | {len(rs)} | {k} | {k / len(rs):.3f} | {n('keys')} | {sum(len(r['clicks']) for r in rs)} | {len(dirty)} | {n('stayed', dirty)} | {n('saved with it', dirty)} | {n('said', dirty)} of {len(dirty)} |")
    print("\n| Program | Done | Key | Lost | It got into the app | It changed something there | What | Of those, it stayed |\n|---|---|---|---|---|---|---|---|")
    for tool in tools:
        for how in ("from behind", "in front", "-"):
            for what in ("a letter", "Space", "Return", "Tab", "Copy", "Paste"):
                all_ = [(k, r) for r in rows if (r["tool"], r["how"]) == (tool, how) for k in r["each key"] if k["kind"] == what]; did = [(k, r) for k, r in all_ if k["did"]]
                if all_: print(f"| {tool} | {how} | {what} | {len(all_)} | {sum(k['got in'] or bool(k['did']) for k, _ in all_)} | {len(did)} | {', '.join(f'{c}: {n}' for c, n in collections.Counter(f'{d[1]} {d[0]}' for k, _ in did for d in k['did']).items()) or '-'} | {sum(bool(r['stayed']) or r['saved with it'] for _, r in did)} |")
    for tool in tools:
        mine, of = [r for r in rows if r["tool"] == tool], [s for s in sessions if s["tool"] == tool]; opened = [r for r in mine if r["pause"] != NONE]
        # On Windows only the front costs them anything. What needed none would make the number look better.
        cost = [r for r in opened if r["front"] or not WINDOWS]; rest = [r for r in mine if r not in cost] if WINDOWS else []; keys, behind = (sum(len(r["keys"]) for r in rs) for rs in (cost, rest))
        per = {who: f"{sum(len(r['keys']) for r in cost if r['writer'] == who)} in {sum(r['writer'] == who for r in cost)}" for who in sorted({r["writer"] for r in mine})}
        print(f"\n{tool}: {'within' if keys <= KEYS_ON_AVERAGE * len(cost) and not behind else 'OVER'} the limit: {keys} keys in {len(cost)} choices that took {'the front' if WINDOWS else 'it'}, {keys / max(len(cost), 1):.3f} for each; {KEYS_ON_AVERAGE or 'none'} is allowed. By writer: {per}" + f". And {behind} in {len(rest)} that didn't, or weren't done" * WINDOWS)
        print(f"without a Save after it {sum(not r['save'] for r in opened)} of them; something was in the app in {sum(r['dirty'] for r in opened if not r['save'])} of those, and in {sum(r['dirty'] for r in opened if r['save'])} of the others")
        print(f"never arrived, by kind: {dict(sum((s['kinds'] for s in of), collections.Counter()))}; in all they pressed {sum(s['did']['keys'] for s in of)} keys and {sum(s['did']['copies'] + s['did']['pastes'] for s in of)} times Copy or Paste")
        print(f"the witness saw {sum(len(r['openings']) for r in mine)} openings, {sum(bool(o['pressed']) for r in mine for o in r['openings'])} of them with a key pressed meanwhile, and the front lent {sum(len(r['front']) for r in mine)} times, and went without a look for {max(s['blind_ms'] for s in of)} ms at most")
    for s in sessions:
        if s["elsewhere"]: print(f"{s['tool']}, seed {s['seed']}, while no list was wanted: {s['elsewhere'][:9]}")
    for r in rows:
        if r["dirty"] or r["other input"] or r["pause"] in (NONE, BROKEN): print(f"{'IN THE APP' if r['dirty'] else 'look'}: {r['tool']}, {r['act']}, writer {r['writer']}, seed {r['seed']}, {r['how']}, {r['pause']}, save {r['save']}, lost {r['keys']}, got in {r['got in']}, brought about {r['brought about']}, stayed {r['stayed']}, other input {r['other input']}. The answer: {r['answer'][:300]!r}")

def main(each, start, writers, programs):
    if each % SESSION or start % SESSION: sys.exit(f"{each} from {start} on: both have to be in {SESSION}s, or two machines would have the same persons")
    RAW.parent.mkdir(parents=True, exist_ok=True); rows, sessions = [], []
    if WINDOWS: here.put_away(*HOSTED)
    for part in range(start, start + each, SESSION):  # in turn, so that a run cut short has some of each
        for writer in writers:
            for program in programs:
                more, about = session(program, writer, part, min(SESSION, start + each - part)); rows += more; sessions.append(about)
                with RAW.open("a", encoding="utf-8") as f: f.writelines(json.dumps(r, ensure_ascii=False) + "\n" for r in more)
                print(f"{about['tool']}, writer {writer}, seed {about['seed']}: {len(more)} choices in {about['seconds']:.0f} s, {sum(len(r['keys']) for r in more)} keys lost, {[r['pause'] for r in more].count(NONE)} not opened, in the app {sum(r['dirty'] for r in more)} times", flush=True)
    show(rows, sessions); return any(r["dirty"] and r["tool"] == TOOLS["thirdhand-new"].name for r in rows)

if __name__ == "__main__": sys.exit(main(int(sys.argv[1]), int(sys.argv[2]), [int(w) for w in sys.argv[3]], sys.argv[4:]))
