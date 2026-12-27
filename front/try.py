"""How late macOS reports the app in front, and what shows a panel that takes the keyboard without activating its app.
Only for GitHub's hosted Macs: it takes the front and sends keys."""
import json, os, queue, subprocess, sys, threading, time
from pathlib import Path

if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("try.py takes the front and sends keys: only on a hosted machine")

OUT = Path("front/out")
BEGAN = time.monotonic()
lines, new = [], threading.Condition()
report = []


class Program:
    def __init__(self, name, *args):
        self.name = name
        self.p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        threading.Thread(target=self.pump, daemon=True).start()

    def pump(self):
        for line in self.p.stdout:
            at, who, what, about = line.rstrip("\n").split("\t")
            with new:
                lines.append((int(at), who, what, about))
                new.notify_all()

    def do(self, line):
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()


def wait(who, what, about="", since=0, limit=5.0):
    """The first such line after `since`, or nothing in time."""
    end = time.monotonic() + limit
    with new:
        while True:
            hit = next((l for l in sorted(lines) if l[0] > since and l[1] == who and l[2] == what and about in l[3]), None)
            if hit or time.monotonic() > end:
                return hit
            new.wait(max(0.001, end - time.monotonic()))


def now():
    return time.clock_gettime_ns(time.CLOCK_UPTIME_RAW)


def say(text):
    print(f"[{time.monotonic() - BEGAN:5.1f} s] {text}", flush=True)


def middle(ms):
    ms = sorted(ms)
    return f"{ms[len(ms) // 2]:.1f} ms, most {ms[-1]:.1f}" if ms else "never"


def switch(title, n, change, reason, base):
    """Has the front go to and fro. `base(name)` is the line that the reports are measured against."""
    ears = [("notification", "activated"), ("frontmost", "is"), ("menu bar", "is"), ("focused app", "is")]
    late = {who: [] for who, _ in ears}
    missed = {who: 0 for who, _ in ears}
    for i in range(n):
        name = ("Two", "One")[i % 2]
        since = now()
        change(name)
        from_ = wait(*base(name), since=since, limit=3)
        if not from_:
            say(f"{title}: nothing to measure from, {name}")
            continue
        for who, what in ears:
            hit = wait(who, what, name, since=since, limit=1)
            if hit:
                late[who].append((hit[0] - from_[0]) / 1e6)
            else:
                missed[who] += 1
        time.sleep(0.15)
    row = {"case": title, "measured from": reason, "times": n, **{who: middle(ms) + (f"; missed {missed[who]}" if missed[who] else "") for who, ms in late.items()}}
    report.append(row)
    say(json.dumps(row))


def look(why):
    since = now()
    host.do(f"look {why}")
    wait("look", why, "windows=", since=since)
    asn = subprocess.run(["lsappinfo", "front"], capture_output=True, text=True, timeout=5).stdout.strip()
    front = subprocess.run(["lsappinfo", "info", "-only", "name", asn], capture_output=True, text=True, timeout=5).stdout.strip()
    got = [l[3] for l in sorted(lines) if l[0] > since and l[1] == "look" and l[2] == why] + [f"lsappinfo={front}"]
    return got


def scene(title, does, settle=0.7):
    """Does something and tells everything that was reported of it."""
    since = now()
    does()
    time.sleep(settle)
    seen = look(title.replace(" ", "-"))
    key = now()
    host.do("key 0")
    time.sleep(0.4)
    got = [l[1] for l in sorted(lines) if l[0] > key and l[2] == "got a key"]
    heard = [f"+{(l[0] - since) / 1e6:.1f} ms {l[1]}: {l[2]} {l[3]}" for l in sorted(lines) if since < l[0] < key and l[1] not in ("look",)]
    row = {"case": title, "heard": heard, "seen": seen, "a key went to": got or "none of ours"}
    report.append(row)
    say(json.dumps(row, indent=1))


try:
    host = Program("host", "front/out/host", "host")
    apps = {n: Program(n, f"front/out/{n}.app/Contents/MacOS/{n}", "app", n) for n in ("One", "Two", "Launcher")}
    pid = {}
    for n in apps:
        ready = wait(n, "ready", limit=20)
        assert ready, f"{n} didn't start"
        pid[n] = int(ready[3])
    time.sleep(1)
    host.do(f"front {pid['One']}")
    assert wait("One", "active", limit=5), "One didn't come forward"
    time.sleep(0.5)

    switch("we bring it forward", 40, lambda n: host.do(f"front {pid[n]}"), "just before we ask", lambda n: ("host", "asks", n))
    switch("the same, from the app's side", 40, lambda n: host.do(f"front {pid[n]}"), "the app says it is active", lambda n: (n, "active"))
    switch("the app is opened, as by a click in the Dock", 20, lambda n: subprocess.run(["open", f"front/out/{n}.app"], timeout=5), "the app says it is active", lambda n: (n, "active"))

    # Two hangs in front, and the front goes back to One meanwhile.
    def hanging(give_first):
        late, stuck = {k: [] for k in ("the call took", "notification", "frontmost", "focused app")}, []
        for _ in range(8):
            if give_first:
                host.do(f"front {pid['Two']}")
                wait("Two", "active", since=now() - 1, limit=2)
                time.sleep(0.3)
            to = "One" if give_first else "Two"
            apps["Two"].do("hang 1500")
            time.sleep(0.1)
            since = now()
            host.do(f"front {pid[to]}")
            asks = wait("host", "asks", to, since=since)
            asked = wait("host", "asked", since=since)
            late["the call took"].append((asked[0] - asks[0]) / 1e6)
            stuck.append(asked[3])
            for who, what in (("notification", "activated"), ("frontmost", "is"), ("focused app", "is")):
                if hit := wait(who, what, to, since=since, limit=3):
                    late[who].append((hit[0] - asks[0]) / 1e6)
            wait("Two", "back", since=since, limit=4)
            time.sleep(0.3)
            host.do(f"front {pid['One']}")
            time.sleep(0.3)
        row = {"case": "an app that hangs " + ("gives the front up" if give_first else "comes forward"), "measured from": "just before we ask", "answers": stuck, **{k: f"{middle(v)} ({len(v)} of 8)" for k, v in late.items()}}
        report.append(row)
        say(json.dumps(row))
    hanging(True)
    hanging(False)

    # Two hangs and is asked to come forward; we give up, and want One to stay in front.
    def given_up(way, after):
        rows = []
        for _ in range(5):
            host.do(f"front {pid['One']}")
            time.sleep(0.4)
            apps["Two"].do("hang 1500")
            time.sleep(0.1)
            since = now()
            host.do(f"{way} {pid['Two']}")
            asked = wait("host", "asked", since=since)
            if after:
                host.do(f"front {pid['One']}")
            back = wait("Two", "back", since=since, limit=4)
            time.sleep(0.5)
            ms = lambda l: l and round((l[0] - since) / 1e6, 1)
            came = [l for l in sorted(lines) if l[0] > since and l[1:4] == ("notification", "activated", "Two")]
            rows.append({"answer": asked[3], "answered after": ms(asked), "awake after": ms(back), "Two reported in front after": [ms(l) for l in came], "in front at the end": look("given-up")[0]})
        report.append({"case": f"an app that hangs is asked by '{way}'" + (", then One is asked again" if after else ""), "tries": rows})
        say(json.dumps(report[-1], indent=1))
    given_up("front", True)
    given_up("activate", False)
    given_up("activate", True)
    host.do(f"front {pid['One']}")
    time.sleep(0.4)
    switch("we ask macOS and not the app", 20, lambda n: host.do(f"activate {pid[n]}"), "just before we ask", lambda n: ("host", "asks", n))

    # A host whose main thread is busy for a second.
    since = now()
    host.do("busy 1000")
    wait("host", "main thread busy", since=since)
    host.do(f"front {pid['Two']}")
    active = wait("Two", "active", since=since)
    time.sleep(0.2)
    during = look("busy")
    free = wait("host", "main thread free", since=since)
    told = wait("notification", "activated", "Two", since=since)
    report.append({"case": "our main thread is busy for 1 s", "Two is active and": during, "the notification came, ms after Two was active": told and (told[0] - active[0]) / 1e6, "ms after the thread was free": told and (told[0] - free[0]) / 1e6})
    say(json.dumps(report[-1], indent=1))
    host.do(f"front {pid['One']}")
    time.sleep(0.5)

    scene("nothing special", lambda: None)
    scene("a panel that activates nothing opens", lambda: apps["Launcher"].do("panel"))
    scene("the panel closes", lambda: apps["Launcher"].do("close"))
    host.do(f"front {pid['One']}")
    time.sleep(0.5)
    scene("Spotlight opens", lambda: host.do("key 49 cmd"), settle=1.5)
    subprocess.run(["screencapture", "-x", OUT / "spotlight.png"], timeout=10)
    # The first Escape only clears what was typed.
    scene("Spotlight closes", lambda: (host.do("key 53"), time.sleep(0.4), host.do("key 53")), settle=1)
    host.do(f"front {pid['One']}")
    time.sleep(0.5)
    scene("the app in front hides", lambda: apps["One"].do("hide"))
    scene("a hidden app is asked to come forward", lambda: host.do(f"front {pid['One']}"))
    scene("it is shown first", lambda: (host.do(f"show {pid['One']}"), host.do(f"front {pid['One']}")))
    host.do(f"front {pid['Two']}")
    time.sleep(0.5)
    scene("the app in front is killed", lambda: apps["Two"].p.kill())
    host.do(f"front {pid['One']}")
    time.sleep(0.5)
    scene("the app in front quits", lambda: apps["One"].do("quit"))
finally:
    (OUT / "lines.tsv").write_text("\n".join("\t".join(map(str, l)) for l in sorted(lines)))
    (OUT / "report.json").write_text(json.dumps(report, indent=1))
    for name in ("host", "One", "Two", "Launcher"):
        subprocess.run(["pkill", "-KILL", "-x", name])
say("finished")
