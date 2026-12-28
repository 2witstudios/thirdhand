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
SOON = 500_000  # µs from the person's key until it is in the app

def forms(job):
    """The forms to save, each with whether its checkbox has to change."""
    was = False
    for p in PEOPLE if job == "three forms" else PEOPLE[:1]: yield p, p["newsletter"] != was; was = p["newsletter"]

def asked(job, row):
    """A field may be written letter by letter, so any beginning of its text will do. A key of the person's that happens to be the next letter can't be told from that."""
    what, control, value = row["what"], row["control"] or "", row["value"]
    if "form" not in job: return (what, control, value) in ASKED[job] or what == "changed" and any(w == what and c == control and isinstance(value, str) and v.startswith(value) for w, c, v in ASKED[job] if v)
    wanted = [p for p, _ in forms(job)]
    if what == "saved": return value in wanted
    of = [p[FIELDS[control]] for p in wanted] if what == "changed" and control in FIELDS else []
    return value in of or control in ("Full name", "Email") and isinstance(value, str) and any(v.startswith(value) for v in of)

KEYS = {"\r": "Return", "Enter": "Return", "\t": "Tab"}

def theirs(rows, report):
    """The keys and clicks in the app that never arrived in the person's window: theirs, and not the tool's. The first runs, up to 52205222173, kept no keys of an app."""
    lost = [(report["began"] + n["at_ms"] * 1000, n["what"].split(" ", 1)) for n in report.get("never_arrived", ())]
    def same(r, kind, what):
        if kind in ("down", "up"): return r["what"] == "mouse"
        # A page doesn't tell a letter from the same with Command.
        return r["what"] == "key" and (KEYS.get(r["value"], r["value"]) == what if kind == "key" else r["value"] in {"copy": ("⌘c", "c", "\x03"), "paste": ("⌘v", "v", "\x16")}[kind])
    return [r for r in rows if r["what"] in INPUT and any(-SOON / 10 <= r["at"] - at <= SOON and same(r, *what) for at, what in lost)]

def dirt(run):
    """What was in the app that the job didn't ask for, also when it was put right later."""
    rows, job, seen, found = run["record"], run["job"], [], theirs(run["record"], run["person"])
    for r in rows:
        if r["what"] in ABOUT + INPUT: continue
        row = (r["what"], r["control"], str(r["value"]))
        # Doing a thing once more than asked isn't clean either. A field may be written as often as it takes.
        if not asked(job, r) or r["what"] not in ("changed", "answered") and row in seen: found.append(r)
        seen.append(row)
    return found

def lost(report): return any("never arrived" in l["what"] for l in report["lost"]) or any(o["keys"] for o in report.get("openings", ()))

def clean(run):
    """Whether nothing the person typed or clicked was ever in the app. What a tool does there itself, as Cua Driver writes a space in a page's field and takes it out again,
    is no fault of this kind: the person lost nothing then. Where they did lose something, whatever wasn't asked for is put down to that."""
    return not (theirs(run["record"], run["person"]) or lost(run["person"]) and dirt(run))
