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

KEYS = {"\r": "Return", "Enter": "Return", "\t": "Tab", "Space": " "}

def named(key):
    """A key as the witness names it. The apps each log it in their own way: win32 its number, winforms, WPF and WinUI "Q" and "Space", and a page and the Mac's apps "q" and " "."""
    if isinstance(key, int): key = {13: "Return", 9: "Tab"}.get(key) or (chr(key) if key in (32, *range(48, 58), *range(65, 91)) else f"key {key}")  # 121 is F10, and no "y"
    return KEYS.get(key) or (key.lower() if isinstance(key, str) and len(key) == 1 else key)

BUTTON = {"1": "down", "mousedown": "down", "Pressed": "down", "2": "up", "mouseup": "up", "Released": "up"}  # as each app's log calls it
SLACK = 40_000  # µs by which the time from a down to its up may differ in the app. A person's is 70 ms and more, a tool's some 2

def theirs(rows, report):
    """The keys and clicks in the app that never arrived in the person's window: theirs, and not the tool's. The first runs, up to 52205222173, kept neither their clock nor the app's keys: of
    those this knows nothing. A down has to be a down, and as long before its up as the person's. A letter that the tool typed by key just then can't be told from the same of theirs."""
    if "began" not in report: return []
    never = [(report["began"] + n["at_ms"] * 1000, *n["what"].split(" ", 1)) for n in report["never_arrived"]]; found, clicks = [], []
    def soon(r, at): return -SOON / 10 <= r["at"] - at <= SOON
    # A page doesn't tell a letter from the same with Command.
    def same(r, kind, what): return r["what"] == "key" and (named(r["value"]) == what if kind == "key" else named(r["value"]) in {"copy": ("⌘c", "c", "\x03"), "paste": ("⌘v", "v", "\x16")}.get(kind, ()))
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

ENDS = {"far down a list": ("selected", "Parcel 1150"), "menu bar": ("menu", None), "a late answer": ("answered", None), "a dialog": ("renamed", "Nova"), "file picker": ("attached", None), "radio of its own": ("chosen", "Own two")}

def came_out(run):
    """The rows that decide how a job came out, by the app's record as it is when the person's round is over, whichever tool it was. None if it came out wrong. What is done again with the same outcome
    changes nothing, so that it doesn't matter when anybody looks. That it was done again is in `dirt`."""
    rows, job = run["record"], run["job"]
    if "form" not in job:
        what, value = ENDS[job]; ends = [r for r in rows if r["what"] == what]
        wanted = lambda r: r["control"] == "Actions > Refresh" if what == "menu" else value is None or r["value"] == value
        if not ends or not wanted(ends[-1]) or job == "a late answer" and "All is well" not in run["answer"]: return None
        return [next(r for i, r in enumerate(ends) if all(map(wanted, ends[i:])))]
    saves = [r for r in rows if r["what"] == "saved"]; saves = [r for i, r in enumerate(saves) if not i or r["value"] != saves[i - 1]["value"]]; want = [p for p, _ in forms(job)]
    if [r["value"] for r in saves[-len(want):]] != want: return None
    return [r for s in saves[-len(want):] for r in (*(c for name in ("Plan", "Newsletter") for c in [r for r in rows[:rows.index(s)] if (r["what"], r["control"]) == ("changed", name)][-1:]), s)]

# Keys that do nothing by themselves, as `named` gives them. The witness doesn't name them, so nobody can say whose one is.
HELD = {*(f"key {n}" for n in (16, 17, 18, *range(160, 166))), *(side + key for side in ("", "Left", "Right") for key in ("Ctrl", "Control", "Shift", "Alt", "Menu")), "ControlKey", "ShiftKey", "LControlKey", "RControlKey", "LShiftKey", "RShiftKey", "LMenu", "RMenu"}
AT_ONCE = 50_000  # µs from a key or click of the person's until what it did in the app. The most seen for a form saved once more after their Space is 36 ms

def set_off(run, row):
    """The person's key or click that may have done this in the app, as (its name, ms before it): Space, Return, a click, or the first letter of what was chosen, if it never reached their own window. It wasn't theirs where
    the app logged a key or click after it, just before this, that the person never made: then the tool did it."""
    report = run["person"]; name = row["control"].split(" > ")[-1] if row["what"] == "menu" else row["value"] if row["control"] == "Plan" else ""
    def may(what): return what.startswith("up") or what in ("key  ", "key Return") or bool(name) and what.lower() == f"key {name[0].lower()}"
    if "began" not in report:
        # The first records have neither the person's clock nor the names of the keys that a list took. What they can't rule out may have been so.
        return next(((what, None) for what in [*missing(report), *["a key that a list took"] * (row["control"] == "Plan" and listed(report) > 0)] if may(what) or "list" in what), None)
    by = next(((n["what"], late / 1000) for n in sorted(report["never_arrived"], key=lambda n: -n["at_ms"]) if may(n["what"]) and 0 <= (late := row["at"] - report["began"] - n["at_ms"] * 1000) <= AT_ONCE), None)
    last = next((r for r in reversed(run["record"][:run["record"].index(row)]) if r["what"] == "mouse" or r["what"] == "key" and named(r["value"]) not in HELD), None)
    return None if by and last and row["at"] - last["at"] < by[1] * 1000 and last not in theirs(run["record"], report) else by

def whose(run):
    """What a right result hangs on that the person may have done and not the tool: [(row, their key, ms before it)]. Then nobody knows whose doing it is, and it isn't counted as right."""
    return [(r, *by) for r in came_out(run) or () if (by := set_off(run, r))]
