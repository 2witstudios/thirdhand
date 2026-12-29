"""Trial: whether a page's own fields say where a key landed. told.py page|gap|short|signs|ends|sites chrome|edge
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

def ends():
    """A text that ends with a line break: Return, and then the next letter. In half of the rounds the cursor goes elsewhere just then. With TRIAL_CUT the hands leave out line breaks at the end as they
    compare, and a Backspace that takes a line break away has to be told as here though it went elsewhere. No Return: it is told nothing of, as a key that moves the cursor."""
    here.chrome_up = functools.partial(here.chrome_up, browser=EXE); wrongs = {}
    for fault in ("", "TRIAL_CUT"):
        os.environ.pop("TRIAL_CUT", None); fault and os.environ.update({fault: "1"}); mcp.stop(); globals()["c"] = mcp.start(full=True); app = check.App("web", page="landed.html"); table = collections.Counter(); wrong = 0
        try:
            for n in range(24 if fault else 96):
                key = "backspace" if fault else ("return", "z", "space", "backspace")[n % 4]; away = bool(fault) or n // 4 % 2; text, at = [("An%0A", 3), ("An%0A%0A", 4)][n % 2] if fault else [("An%0A", 3), ("An%0A", 2), ("An%0A%0A", 4), ("An", 2)][n // 8 % 4]
                words = f"signs notes {text} {at} {at} {'away' if away else '-'} {random.randrange(0, 400)} {random.choice((500, 800))} {n} end"
                in_front(int(app.id)); rows, was = len(app.rows()), len(traced()); ok, out, ms = c.act(app.id, ("type", "Round", words), ("press", key)); new = traced()[was:]; says = verdicts(new)
                app.told("moved", words, seconds=3 if away else .1); time.sleep(.15); got = app.rows()[rows:]; there = [r["control"] for r in pressed(got, key, new)]; told = says[-1][1] if says else "no key: " + (out.strip().splitlines() or [""])[-1][:120]
                table[key, text, at, f"landed in {there}", f"told {told}"] += 1
                if n < 8 and not fault: print("\n".join("       " + l.split(" ", 1)[1][:200] for l in new if "DIFFER" in l or "ANOTHER" in l), flush=True)
                if told == "here" and there != ["notes"] or told == "password": wrong += 1; print(f"WRONG  {fault} {words}, {key}: told {told}, landed in {there}", flush=True)
        finally: app.close()
        wrongs[fault] = wrong
        for k, v in sorted(table.items(), key=str): print(f"ENDS {fault} {v:4}x {' | '.join(map(str, k))}")
    print(f"TOTAL {NAME}, a line break at the end: {wrongs[''] } wrong; with line breaks left out {wrongs['TRIAL_CUT']} wrong" + ("" if wrongs["TRIAL_CUT"] else ": NOT NOTICED, so this shows nothing"), flush=True)

SITES = """https://duckduckgo.com/ https://www.bing.com/ https://github.com/login https://pypi.org/ https://developer.mozilla.org/en-US/ https://docs.python.org/3/
https://archive.org/ https://www.openstreetmap.org/ https://news.ycombinator.com/login https://crates.io/ https://www.gutenberg.org/ https://html.duckduckgo.com/html/
https://www.google.com/ https://www.youtube.com/ https://www.npmjs.com/ https://docs.rs/ https://www.python.org/ https://www.w3schools.com/ https://gitlab.com/users/sign_in https://huggingface.co/models https://www.wikidata.org/w/index.php?search=
https://en.wiktionary.org/w/index.php?search= https://commons.wikimedia.org/w/index.php?search= https://learn.microsoft.com/en-us/search/ https://www.loc.gov/ https://www.nasa.gov/ https://www.ebay.com/ https://www.imdb.com/ https://hub.docker.com/search
https://www.bbc.co.uk/search https://stackoverflow.com/search https://www.goodreads.com/ https://openlibrary.org/ https://www.usa.gov/ https://www.rottentomatoes.com/ https://packagist.org/""".split()
def asks(p, url, ref, before):
    """Where the letters went: every field of the page and what it holds, what the page says has the focus, and a picture of the screen."""
    name = re.sub(r"\W+", "-", url)[:60]; out = here.OUT if hasattr(here, "OUT") else pathlib.Path(__file__).parent / "out"; out.mkdir(exist_ok=True)
    shot = f"Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object Drawing.Bitmap $b.Width, $b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save('{out / (name + '-' + NAME + '.png')}')"
    subprocess.run(["pwsh", "-NoProfile", "-Command", shot], timeout=30); now = c.look(str(p.pid))[1]
    print(f"   {url}: the field was {[l.strip()[:120] for l in before.splitlines() if f'[{ref}]' in l]}; fields now: {[l.strip()[:120] for l in now.splitlines() if re.search(r'(textfield|searchfield|combobox|textarea|textbox)', l)][:8]}; new lines: {[l.strip()[:100] for l in now.splitlines() if l not in before.splitlines()][:8]}", flush=True)
    code = "Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; $f = [Windows.Automation.AutomationElement]::FocusedElement; $c = $f.Current; $v = $null; [void]$f.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern, [ref]$v); $t = $null; [void]$f.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$t); \"$($c.ControlType.ProgrammaticName) name '$($c.Name)' class '$($c.ClassName)' id '$($c.AutomationId)' at $($c.BoundingRectangle) value '$(if ($v) { $v.Current.Value })' text '$(if ($t) { $t.DocumentRange.GetText(80) })'\""
    print("   has the focus:", subprocess.run(["pwsh", "-NoProfile", "-Command", code], capture_output=True, text=True, timeout=30).stdout.strip()[:400], flush=True)

ERRORS = re.compile(r"too many requests|access denied|forbidden|\b(?:403|404|429|50[0234])\b|error|just a moment|not found|blocked|can.t be reached|captcha", re.I)
def the_page(seen):
    """What is told of the page itself, and its title: a browser has fields of its own, told after the page, and they were taken for the page's once."""
    lines = seen.splitlines(); at = next((i for i, l in enumerate(lines) if re.match(r" *(?:\[e\d+\] )?page \"", l)), None)
    if at is None: return "", ""
    deep = lambda l: len(l) - len(l.lstrip(" ")); end = next((i for i in range(at + 1, len(lines)) if lines[i].strip() and deep(lines[i]) <= deep(lines[at])), len(lines))
    return "\n".join(lines[at:end]), re.search(r'page "([^"]*)', lines[at])[1]
# What has the cursor by Windows' own word, each time that changes, and when. No text of a field.
POLL = r"""Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; $was = ''; $end = [DateTimeOffset]::UtcNow.AddSeconds(6); [Console]::WriteLine('ready')
while ([DateTimeOffset]::UtcNow -lt $end) { try { $c = [Windows.Automation.AutomationElement]::FocusedElement.Current; $now = "$($c.ControlType.ProgrammaticName -replace 'ControlType.')|$($c.Name)|$($c.AutomationId)|$($c.IsPassword)" } catch { $now = 'untold|||' }
 if ($now -ne $was) { [Console]::WriteLine("$([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())|$now"); $was = $now }; Start-Sleep -Milliseconds 10 }"""
def clicked():
    """A click alone on the first field of each page, just opened: what has the cursor then, and from when."""
    exe = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], EXE)).exists()); all = collections.Counter()
    for url in SITES:
        p = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp(prefix='proof-')}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url])
        try:
            time.sleep(7); clicks.bring(p.pid); time.sleep(3); inside, title = the_page(c.look(str(p.pid))[1])
            if not inside or ERRORS.search(title) or len(inside.splitlines()) < 40 and ERRORS.search(inside): all["not the page"] += 1; continue
            field = re.search(r'\[(e\d+)\] (?:textfield|searchfield|combobox|textarea|textbox)[^\n]*', inside)
            if not field: all["no field"] += 1; continue
            w = subprocess.Popen(["pwsh", "-NoProfile", "-Command", POLL], stdout=subprocess.PIPE, text=True); w.stdout.readline(); time.sleep(.5); at = time.time() * 1000
            ok, out, ms = c.act(str(p.pid), ("click", field[1])); done = time.time() * 1000; rows = [l.rstrip("\n").split("|") for l in w.stdout]; w.wait()
            kinds = [(round(float(r[0]) - at), r[1], r[2][:40], r[3][:30], r[4]) for r in rows if len(r) > 4]; writes = lambda k: k[1] in ("Edit", "ComboBox", "Document") and k[1] != "Document"
            there = [k for k in kinds if writes(k) and k[0] > 0]; begins = writes(kinds[0]) if kinds else False; end = kinds[-1] if kinds else None
            how = "was in a field before" if begins and not there else "in a field" if end and writes(end) else "in something that takes no text"
            if there and there[0][0] > done - at: how += ", only after the step had answered"
            all[how] += 1; print(f"CLICK {url}: {field[0][:70]}: {how}; answered after {ms} ms; the cursor by time: {kinds[:8]}; {out[:170]!r}", flush=True)
        finally: p.terminate(); p.wait()
    print(f"TOTAL {NAME}, a click alone on the first field of a page: {dict(all)}", flush=True)
def sites():
    """One letter, another and one taken away again, in the first field of ordinary pages. Nothing is ever sent off."""
    exe = next(p for v in ("ProgramFiles", "ProgramFiles(x86)") if (p := pathlib.Path(os.environ[v], EXE)).exists()); all, secrets = collections.Counter(), collections.Counter()
    for url in SITES:
        p = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp(prefix='proof-')}", "--no-first-run", "--no-default-browser-check", "--disable-sync", url])
        try:
            time.sleep(7); clicks.bring(p.pid); time.sleep(3); ok, seen, ms = c.look(str(p.pid)); inside, title = the_page(seen); print(f"PAGE {url}: title {title!r}, {len(inside.splitlines())} lines", flush=True)
            if not inside or ERRORS.search(title) or len(inside.splitlines()) < 40 and ERRORS.search(inside): print(f"SITE {url}: NOT THE PAGE, so it doesn't count: {[l.strip()[:80] for l in inside.splitlines()][:12]}", flush=True); secrets["not the page"] += 1; continue
            field = re.search(r'\[(e\d+)\] (?:textfield|searchfield|combobox|textarea|textbox)[^\n]*', inside)
            if not field: print(f"SITE {url}: no field found: {[l.strip()[:70] for l in (inside or seen).splitlines()][:14]}", flush=True); secrets["no field"] += 1; continue
            was = len(traced()); ok, out, ms = c.act(str(p.pid), ("click", field[1]), *[("press", k) for k in (("5", "7") if "archive.org" in url else ("z", "q"))], ("press", "backspace")); new = traced()[was:]; says = verdicts(new); went = sum(l.endswith("a key goes") for l in new); all.update(s[1] for s in says); all["sent, and no sign: counts as not known"] += went - len(says); all["never sent: doesn't count"] += 3 - went; holds = {b[2] for b in before(new)}; secrets.update(holds)
            print(f"SITE {url}: {field[0][:80]} -> {[(s[1], round(s[2])) for s in says]}, passwords {holds}, asked in {[round(b[1], 1) for b in before(new)]} ms{'' if len(says) == 3 else ': ' + out[-260:]!r}", flush=True)
            if len(says) != 3 or any(s[1] != "here" for s in says): print(f"   {url}: {went} of 3 keys went, each judged for {meant(new)}; the answer: {out[:900]!r}", flush=True); asks(p, url, field[1], seen)
        finally: p.terminate(); p.wait()
    print(f"TOTAL {NAME} on ordinary pages, keys that type: {dict(all)}"); print(f"TOTAL {NAME} on ordinary pages, password fields: {dict(secrets)}")

try: {"page": page, "gap": gap, "short": short, "signs": signs, "ends": ends, "sites": sites, "clicked": clicked}[PART]()
finally: mcp.stop()
