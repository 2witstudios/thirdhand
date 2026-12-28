"""What each job asks for, and what an app was told besides. Nothing is left out by name: whatever a job didn't ask for counts."""
PEOPLE = [{"name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}, {"name": "Grace Hopper", "email": "grace@example.com", "plan": "Enterprise", "newsletter": False},
          {"name": "Alan Turing", "email": "alan@example.com", "plan": "Free", "newsletter": True}]
FIELDS = {"Full name": "name", "Email": "email", "Plan": "plan", "Newsletter": "newsletter"}
ASKED = {  # every row but those of the forms, as (what, control, value)
    "far down a list": [("selected", "Parcels", "Parcel 1150")], "menu bar": [("menu", "Actions > Refresh", None)], "a late answer": [("pressed", "Check", None), ("answered", "Check", None)],
    "a dialog": [("pressed", "Rename…", None), ("changed", "New name", "Nova"), ("renamed", "New name", "Nova")], "file picker": [("pressed", "Attach…", None), ("attached", "Attach…", None)], "radio of its own": [("chosen", "Own radios", "Own two")]}
# Of the app itself, and no input. What the front costs the person, the witness counts.
ABOUT = ("ready", "place", "front", "front lost", "focus", "focus lost")
INPUT = ("key", "mouse", "scroll")
WRITTEN = ("Full name", "Email", "New name")
SOON = 500_000  # µs from the person's key until it is in the app

def forms(job):
    """The forms to save, each with whether its checkbox has to change."""
    was = False
    for p in PEOPLE if job == "three forms" else PEOPLE[:1]: yield p, p["newsletter"] != was; was = p["newsletter"]

def texts(job, control, form=0):
    """What a job wants in a control, in the form that is being filled in: nothing any more once the last one is saved."""
    if "form" in job: return [p[FIELDS[control]] for p, _ in [*forms(job)][form:form + 1] if control in FIELDS]
    return [v for w, c, v in ASKED[job] if w == "changed" and c == control]

def asked(job, row, form=0, whole=()):
    """Whether the job asked for this. A field may be written letter by letter, so any beginning of its text will do, and so will none, until the whole text was in it (`whole`).
    A key of the person's that happens to be the next letter can't be told from that."""
    what, control, value = row["what"], row["control"] or "", row["value"]
    if what == "saved": return value in [p for p, _ in forms(job)][form:form + 1]
    if what != "changed": return "form" not in job and (what, control, value) in ASKED[job]
    of = texts(job, control, form); return value in of or control in WRITTEN and control not in whole and isinstance(value, str) and any(t.startswith(value) for t in of)

KEYS = {"\r": "Return", "Enter": "Return", "\t": "Tab"}
BUTTON = {"1": "down", "mousedown": "down", "Pressed": "down", "2": "up", "mouseup": "up", "Released": "up"}  # as each app's log calls it
SLACK = 40_000  # µs by which the time from a down to its up may differ in the app. A person's is 70 ms and more, a tool's some 2

def theirs(rows, report):
    """The keys and clicks in the app that never arrived in the person's window: theirs, and not the tool's. The first runs, up to 52205222173, kept neither their clock nor the app's keys: of
    those this knows nothing. A down has to be a down, and as long before its up as the person's. A letter that the tool typed by key just then can't be told from the same of theirs."""
    if "began" not in report: return []
    never = [(report["began"] + n["at_ms"] * 1000, *n["what"].split(" ", 1)) for n in report["never_arrived"]]; found, clicks = [], []
    def soon(r, at): return -SOON / 10 <= r["at"] - at <= SOON
    # A page doesn't tell a letter from the same with Command.
    def same(r, kind, what): return r["what"] == "key" and (KEYS.get(r["value"], r["value"]) == what if kind == "key" else r["value"] in {"copy": ("⌘c", "c", "\x03"), "paste": ("⌘v", "v", "\x16")}.get(kind, ()))
    for at, kind, _ in never:
        if kind == "up" and clicks and [k for _, k in clicks[-1]] == ["down"]: clicks[-1].append((at, kind))
        elif kind in ("down", "up"): clicks.append([(at, kind)])
    pressed = [(r, BUTTON.get(r["value"]["kind"], r["value"]["kind"])) for r in rows if r["what"] == "mouse"]
    for click in clicks:
        for r, _ in pressed:
            late = r["at"] - click[0][0]; hits = [next((r for r, k in pressed if k == kind and abs(r["at"] - at - late) <= SLACK), None) for at, kind in click]
            if hits[0] is r and all(hits) and soon(r, click[0][0]): found += hits
    return [r for r in rows if r in found or any(soon(r, at) and same(r, kind, what) for at, kind, what in never)]

def dirt(run):
    """What was in the app that the job didn't ask for, also when it was put right later. Each form is judged by itself."""
    rows, job, seen, found, form, whole = run["record"], run["job"], [], theirs(run["record"], run["person"]), 0, set()
    for r in rows:
        if r["what"] in ABOUT + INPUT: continue
        row = (r["what"], r["control"], str(r["value"]))
        # Doing a thing once more than asked isn't clean either. A field may be written as often as it takes.
        if not asked(job, r, form, whole) or r["what"] not in ("changed", "answered") and row in seen: found.append(r)
        seen.append(row)
        if r["what"] == "changed" and r["value"] in texts(job, r["control"], form): whole.add(r["control"])
        if r["what"] == "saved": form, whole = form + 1, set()
    return found

def missing(report):
    """The keys and clicks that the person never got, but for those that the witness puts down to an open list."""
    return [l["what"].removeprefix("“").removesuffix("” never arrived") for l in report["lost"] if "never arrived" in l["what"]]

def listed(report):
    """How many keys an open list took. No app's record has those: it has only what they brought about there."""
    return sum(o["keys"] for o in report["openings"])

CLEAN, DIRTY, UNKNOWN = "clean", "not clean", "not known"

def state(run):
    """The one place that decides it, for every tool alike, from the app's record and the person's. Not clean: something of the person's was in the app, or a key or click of theirs is missing,
    wherever it went. Not known: all that is missing was taken by an open list, and nothing in the app shows what became of it. Clean: nothing of theirs is missing.
    What a tool does wrong by itself, as Cua Driver writes a space in a page's field and takes it out again, is no fault of this kind."""
    report = run["person"]
    if missing(report) or theirs(run["record"], report) or listed(report) and dirt(run): return DIRTY
    return UNKNOWN if listed(report) else CLEAN
