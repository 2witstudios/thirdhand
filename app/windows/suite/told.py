"""Trial: whether a page's own fields say where a key landed. told.py page|gap|short|signs|sites chrome|edge
A round: MODE AFTER BUSY TARGET KIND FILL FROM TO SECRET end. `timer`: after so many ms the script is busy, then the cursor goes to the target. `hop`: the first
letter does that. `stay`: busy, and the cursor stays. KIND: plain, upper (the page changes the text itself), full (no more fits), hint (empty, with grey words in it)."""
import collections, functools, os, pathlib, random, re, subprocess, sys, tempfile, time
import clicks, here, mcp
if "CI" not in os.environ: sys.exit("this takes the front and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""
PART, NAME = sys.argv[1:3]; EXE = {"chrome": "Google/Chrome/Application/chrome.exe", "edge": "Microsoft/Edge/Application/msedge.exe"}[NAME]
os.environ["THIRDHAND_TRACE"] = "1"; c = mcp.start(full=True)
def traced(): return here.TRACE.read_text("utf8", errors="replace").splitlines() if here.TRACE.exists() else []
def verdicts(lines):
    """(when, what it says, after how many ms) for each key that went."""
    return [(float(l.split(" ", 1)[0]) * 1000, m[1], int(m[2]) / 1000) for l in lines if (m := re.search(r"LANDED (?!before)(.*) \| after (\d+) us", l))]
FIELDS = {"round": "Round", "name": "Full name", "nick": "Nickname", "notes": "Notes", "secret": "Password", "added": "New secret"}
KEYS = {"space": " ", "backspace": "Backspace", "delete": "Delete", "tab": "Tab", "right": "ArrowRight", "end": "End", "escape": "Escape", "return": "Enter"}; others = collections.Counter()
def pressed(rows, key, lines):
    """The rows of the keys that were pressed. `type` can send keys of its own to a page, and those came before; the two clocks may differ by some 30 ms."""
    went = [float(l.split(" ", 1)[0]) * 1000 for l in lines if l.endswith("a key goes")]; mine = [r for r in rows if r["what"] == "key there" and went and r["value"] == KEYS.get(key, key) and r["at"] / 1000 > went[0] - 40]
    return mine
def meant(lines): return [l.split(" MEANT ", 1)[1].strip() for l in lines if " MEANT " in l]
def where(control, was_for):
    """Where a key landed, by the page's own word, against the field it was judged for."""
    if control is None: return "never arrived"
    if control.startswith("no field"): return "page without a field"
    if was_for.startswith(FIELDS[control]): return "meant field"
    return "password field" if control in ("secret", "added") else "another field"
before = lambda lines: [(int(m[1]) / 1000, int(m[2]) / 1000, m[3]) for l in lines if (m := re.search(r"LANDED before: (\d+) us for the field, (\d+) us in all, passwords and told (.*)", l))]
def middle(all): all = sorted(all); return f"middle {all[len(all) // 2]:.1f} ms, longest {all[-1]:.1f} ms, of {len(all)}" if all else "none"
def in_front(pid):
    if here.front_app().endswith(f" {pid}"): return
    clicks.bring(pid); time.sleep(3); print("       brought to the front:", here.front_app(), flush=True)

def page():
    here.chrome_up = functools.partial(here.chrome_up, browser=EXE); app = check.App("web", page="landed.html"); seed = random.randrange(10**6); random.seed(seed)
    table, waits, costs, bad, early, refused, passwords = collections.Counter(), collections.defaultdict(list), [], [], 0, collections.Counter(), collections.Counter(); ends = time.time() + 420
    fills = [("-", 0, 0), ("Ann", 3, 3), ("Ann", 1, 2), ("Annz", 4, 4), ("Ann", 0, 0)]; n = 0
    try:
        while time.time() < ends:
            n += 1; mode = random.choice(("timer", "timer", "timer", "hop", "hop", "stay")); kind = random.choices(("plain", "upper", "full", "hint"), (7, 1, 1, 3))[0]
            fill, a, b = random.choice([("Ann", 3, 3)] if kind == "full" else [("-", 0, 0)] if kind == "hint" else fills); busy = random.choice((0, 80, 500, 1000, 2000)); key = random.choice(("z", "z", "n", "space", "backspace", "delete")); twice = mode == "hop" or random.random() < .4
            words = f"{mode} {random.randrange(0, 500)} {busy} {random.choice(('secret', 'secret', 'nick'))} {kind} {fill} {a} {b} {random.choice((0, 3))} end"
            in_front(int(app.id)); rows, was = len(app.rows()), len(traced())
            ok, out, ms = c.act(app.id, ("type", "Round", words), *[("press", key)] * (2 if twice else 1)); new = traced()[was:]; says = verdicts(new); end = time.time() + 3
            there = lambda: pressed(app.rows()[rows:], key, new)
            while len(there()) < len(says) and time.time() < end: time.sleep(.02)
            app.told("moved", words, seconds=.1 if mode == "hop" else 4); keys = there(); costs += [x[1] for x in before(new)]; passwords.update(x[2] for x in before(new))
            if len(says) < (2 if twice else 1): refused[(out.strip().splitlines() or ["nothing"])[-1][:170]] += 1
            for i, (at, what, took) in enumerate(says):
                control = keys[i]["control"] if i < len(keys) else None; aim = meant(new); aim = aim[i] if i < len(aim) else "not known"; truth = where(control, aim); doubt = i > 0 and not says[i - 1][1] == "here"; now = "unknown" if what.startswith("unknown") else what
                table[mode, f"busy {busy}", "after one not known" if doubt else "first or after a known one", kind, "empty" if fill == "-" else f"text {fill} {a}-{b}", key, what, truth] += 1; waits[now].append(took)
                if what.startswith("unknown"): waits[what].append(took)
                if i < len(keys) and now != "unknown" and at < keys[i]["at"] / 1000: early += 1
                if now == "here" and truth != "meant field" or now == "password" and truth != "password field":
                    bad.append((doubt, now, truth)); print(f"WRONG  key {i + 1} of `{key}`: told {what} after {took:.0f} ms, meant for {aim}, landed in {truth} ({control}); doubt before it: {doubt}; {words}; keys {[k['control'] for k in keys]}, told {[s[1] for s in says]}\n         " + "\n         ".join(l[:220] for l in new if re.search(r' MEANT | LANDED |a key goes', l)) + f"\n         the page: {[(r['at'] / 1000, r['what'], r['control']) for r in app.rows()[rows:]]}", flush=True)
    finally: app.close()
    print(f"{NAME}, seed {seed}: {n} rounds")
    for k, v in sorted(table.items()): print(f"       {v:4}x {' | '.join(k)}")
    for k, v in waits.items(): print(f"       told `{k}`: {middle(v)}")
    print("       asked before the key:", middle(costs)); print("       password fields, and how many told a length:", dict(passwords)); print("       told before the page wrote the key down:", early)
    for w, k in refused.most_common(8): print(f"       not pressed {k}x: {w}")
    for doubt in (False, True): print(f"TOTAL {NAME}: wrong, {'after one that was not known' if doubt else 'as the first or after a known one'}: {dict(collections.Counter(b[1:] for b in bad if b[0] == doubt))}")

def gap():
    """adds: the page puts in a password field and the cursor into it, and is busy. Does the agent see that field after its key? copy, later: the page itself
    puts the name into the password too, at once or 30 ms later."""
    here.chrome_up = functools.partial(here.chrome_up, browser=EXE); app = check.App("web", page="landed.html"); seed = random.randrange(10**6); random.seed(seed)
    seen, copies, why, waits = collections.Counter(), collections.Counter(), collections.Counter(), []; ends = time.time() + 360; n = 0
    try:
        while time.time() < ends:
            n += 1; adds = n % 4 != 0; busy = random.choice((500, 1000, 1000, 2000)) if adds else 0; key = random.choice(("tab", "right", "end", "escape", "return", "z", "backspace") if adds else ("z", "space", "backspace")); kind = "plain" if adds else random.choice(("copy", "later"))
            words = f"{'adds' if adds else 'stay'} {random.randrange(0, 500)} {busy} name {kind} Ann {random.choice(('3 3', '1 2'))} {random.choice((0, 3))} end"
            in_front(int(app.id)); rows, was = len(app.rows()), len(traced()); ok, out, ms = c.act(app.id, ("type", "Round", words), ("press", key)); after = c.look(app.id)[1]; new = traced()[was:]; says = verdicts(new)
            went = [float(l.split(" ", 1)[0]) * 1000 for l in new if l.endswith("a key goes")]; app.told("moved", words, seconds=4); until = time.time() + 3
            while went and not pressed(app.rows()[rows:], key, new) and time.time() < until: time.sleep(.05)
            time.sleep(.3); got = app.rows()[rows:]; there = [r["control"] for r in pressed(got, key, new)]; others.update((r["control"], r["value"]) for r in got if r["what"] == "key there" and r["control"] not in there); aim = (meant(new) or ["not known"])[-1]; place = where(there[0] if there else None, aim)
            if not went: why[(out.strip().splitlines() or ["nothing"])[-1][:170]] += 1; continue
            if adds:
                fresh = f"New secret {words.split()[1]}"
                if n < 8: print(f"       {words}, `{key}`: {out[:700]!r}", flush=True)
                put = next((r["at"] / 1000 for r in got if r["what"] == "added"), None); when = "after it was put in" if put and went[-1] > put else "before that"; sort = "moves" if key in ("tab", "right", "end", "escape", "return") else "types"
                seen[f"busy {busy}", f"key that {sort}", key, f"went {when}", f"meant for {aim}", place, "the step shows the field" if fresh in out else "THE STEP DOESN'T SHOW IT", "the next look does" if fresh in after else "THE NEXT LOOK DOESN'T", f"told {says[0][1] if says else 'nothing'}"] += 1
                if there == ["added"]: waits.append(went[-1] - put)
            else:
                size = next((r["value"] for r in got if r["what"] == "copied"), None); held = int(words.split()[8]); copies[kind, place, "nothing copied" if size is None else "the password as long as before" if size == held else "the password longer or shorter", f"told {says[0][1] if says else 'nothing'}"] += 1
    finally: app.close()
    print(f"{NAME}, seed {seed}: {n} rounds")
    for k, v in sorted(seen.items()): print(f"GAP    {v:4}x {' | '.join(k)}")
    for k, v in sorted(copies.items()): print(f"COPY   {v:4}x {' | '.join(k)}")
    print("       other keys the page had:", dict(others)); print("       from the field to the key, where it got it:", middle(waits))
    for w, k in why.most_common(8): print(f"       not pressed {k}x: {w}")

def short():
    """A page busy for only 40 to 150 ms. The move is aimed at the moment the key goes, so the share of keys that go astray says nothing: only how many of those are marked does."""
    here.chrome_up = functools.partial(here.chrome_up, browser=EXE); app = check.App("web", page="landed.html"); seed = random.randrange(10**6); random.seed(seed)
    ended, silent, why, takes = collections.Counter(), collections.Counter(), collections.Counter(), [250]; ends = time.time() + 420; n = 0
    try:
        while time.time() < ends:
            n += 1; busy = random.choice((40, 80, 150)); sort = random.choice(("types", "moves")); key = random.choice(("z", "n", "space", "backspace", "delete") if sort == "types" else ("tab", "right", "end", "escape", "return")); mode = random.choice(("timer", "adds"))
            aim_at = sorted(takes[-9:])[len(takes[-9:]) // 2]; after = max(0, round(aim_at - random.uniform(-20, busy + 20)))
            words = f"{mode} {after} {busy} {'secret' if mode == 'timer' else 'name'} plain Ann {random.choice(('3 3', '1 2'))} {random.choice((0, 3))} end"
            in_front(int(app.id)); rows, was = len(app.rows()), len(traced()); ok, out, ms = c.act(app.id, ("type", "Round", words), ("press", key)); new = traced()[was:]; says = verdicts(new)
            went = [float(l.split(" ", 1)[0]) * 1000 for l in new if l.endswith("a key goes")]; app.told("moved", words, seconds=4); until = time.time() + 2
            while went and not pressed(app.rows()[rows:], key, new) and time.time() < until: time.sleep(.02)
            got = app.rows()[rows:]; armed = next((r["at"] / 1000 for r in got if r["what"] == "armed"), None); moved = next((r["at"] / 1000 for r in got if r["what"] == "moved"), None)
            if not went: why[(out.strip().splitlines() or ["nothing"])[-1][:170]] += 1; continue
            if armed and went[-1] > armed: takes.append(went[-1] - armed)
            there = [r["control"] for r in pressed(got, key, new)]; aim = (meant(new) or ["not known"])[-1]; place = where(there[0] if there else None, aim); gap = went[-1] - moved if moved else None
            when = "no move told" if gap is None else "sent before the move" if gap < -30 else "sent after the move" if gap > 30 else "within 30 ms of the move"; told = says[-1][1] if says else "nothing"; step = out.split("2. ", 1)[-1]
            named = "the step names a password field" if re.search(r"password|New secret", step, re.I) else "the step names none"
            ended[f"key that {sort}", key, f"busy {busy}", mode, when, place, f"told {told}", named] += 1
            if place != "meant field":
                silent[f"key that {sort}", key, f"busy {busy}", place, "told as here" if told == "here" else "marked: password" if told == "password" else "marked: isn't known" if told.startswith("unknown") else "NO MARK", named] += 1
                if sum(silent.values()) < 7 or sort == "types" and told in ("here", "nothing"): print(f"ASTRAY `{key}`, {place}, {when} ({gap}), told {told}; {words}: {step[:400]!r}", flush=True)
            elif told == "password": print(f"WRONG  `{key}` landed where it was meant and is told as password; {words}", flush=True)
    finally: app.close()
    print(f"{NAME}, seed {seed}: {n} rounds, {sum(ended.values())} with a key, {sum(why.values())} without")
    for k, v in sorted(ended.items()): print(f"SHORT  {v:4}x {' | '.join(k)}")
    for k, v in sorted(silent.items()): print(f"TOTAL {NAME}, short, astray: {v:4}x {' | '.join(k)}")
    for w, k in why.most_common(8): print(f"       not pressed {k}x: {w}")

def signs():
    """Emoji and line breaks in the text the key goes into: is our sum of what the field then holds the browser's own? A sum that is wrong may only ever end as "isn't known"."""
    from urllib.parse import quote
    units = lambda s: len(s.encode("utf-16-le")) // 2
    here.chrome_up = functools.partial(here.chrome_up, browser=EXE); app = check.App("web", page="landed.html"); table = collections.Counter()
    texts = [("letters", "Ann"), ("one emoji", "An\U0001F600n"), ("a family", "An\U0001F468\u200D\U0001F469\u200D\U0001F467n"), ("a flag", "An\U0001F1E9\U0001F1EAn"), ("a skin", "An\U0001F44D\U0001F3FDn"), ("e and its accent", "Ane\u0301n"), ("a line break", "An\nn"), ("a line's end last", "An\n")]
    try:
        for turn in range(2):
            for name, text in texts:
                for field in ("notes",) if "\n" in text else ("name", "notes"):
                    for key in ("z", "space", "backspace", "delete"):
                        for spot in ("end", "behind it", "before it"):
                            inner = text[2:].removesuffix("n") if name != "letters" else "n"; at = units(text) if spot == "end" else units("An" + inner) if spot == "behind it" else 2
                            words = f"signs {field} {quote(text)} {at} {at} - - - {turn} end"
                            in_front(int(app.id)); rows, was = len(app.rows()), len(traced()); ok, out, ms = c.act(app.id, ("type", "Round", words), ("press", key)); new = traced()[was:]; says = verdicts(new); time.sleep(.15)
                            got = app.rows()[rows:]; there = [r["control"] for r in pressed(got, key, new)]; holds = [r["value"] for r in got if r["what"] == "holds" and r["control"] == field]; told = says[-1][1] if says else "no key: " + (out.strip().splitlines() or [""])[-1][:90]
                            table[name, field, key, spot, "landed in it" if there == [field] else f"landed in {there}", "changed it" if holds else "changed nothing", f"told {told}"] += 1
                            if told not in ("here",) and turn == 0: print(f"SIGN {name}, {field}, {key}, {spot}: told {told}; the page then holds {[ascii(h) for h in holds]}; " + "; ".join(l.split(" ", 1)[1][:200] for l in new if "ANOTHER TEXT" in l), flush=True)
                            if told == "here" and (there != [field] or not holds) or told == "password": print(f"WRONG  {words}, {key}: told {told}, landed in {there}, holds {holds!a}", flush=True)
    finally: app.close()
    for k, v in sorted(table.items()): print(f"SIGNS  {v:4}x {' | '.join(k)}")
    sums = collections.Counter((k[0], k[6]) for k, v in table.items() for _ in range(v))
    for k, v in sorted(sums.items()): print(f"TOTAL {NAME}, signs: {v:4}x {' | '.join(k)}")

SITES = """https://en.wikipedia.org/wiki/Main_Page https://duckduckgo.com/ https://www.bing.com/ https://github.com/login https://pypi.org/ https://developer.mozilla.org/en-US/ https://docs.python.org/3/
https://archive.org/ https://www.openstreetmap.org/ https://news.ycombinator.com/login https://en.wikipedia.org/w/index.php?title=Special:UserLogin https://crates.io/ https://www.gutenberg.org/ https://html.duckduckgo.com/html/""".split()
def sites():
    """One letter, another and one taken away again, in the first field of ordinary pages. Nothing is ever sent off."""
    exe = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], EXE)).exists()); all, secrets = collections.Counter(), collections.Counter()
    for url in SITES:
        p = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp(prefix='proof-')}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url])
        try:
            time.sleep(7); clicks.bring(p.pid); time.sleep(3); ok, seen, ms = c.look(str(p.pid)); inside = seen[seen.find('page "'):] if 'page "' in seen else ""
            field = re.search(r'\[(e\d+)\] (?:textfield|searchfield|combobox|textarea|textbox)[^\n]*', inside)
            if not field: print(f"SITE {url}: no field found: {seen[:300]!r}", flush=True); secrets["no field"] += 1; continue
            was = len(traced()); ok, out, ms = c.act(str(p.pid), ("click", field[1]), ("press", "z"), ("press", "q"), ("press", "backspace")); new = traced()[was:]; says = verdicts(new); all.update(s[1] for s in says); holds = {b[2] for b in before(new)}; secrets.update(holds)
            print(f"SITE {url}: {field[0][:80]} -> {[(s[1], round(s[2])) for s in says]}, passwords {holds}, asked in {[round(b[1], 1) for b in before(new)]} ms{'' if len(says) == 3 else ': ' + out[-260:]!r}", flush=True)
        finally: p.terminate(); p.wait()
    print(f"TOTAL {NAME} on ordinary pages, keys that type: {dict(all)}"); print(f"TOTAL {NAME} on ordinary pages, password fields: {dict(secrets)}")

try: {"page": page, "gap": gap, "short": short, "signs": signs, "sites": sites}[PART]()
finally: mcp.stop()
