"""An app is brought forward with its windows and without them. Does what needs the front work, and how do the windows lie?"""
from common import *

ms = lambda a, b: a and round((a[0] - b) / 1e6, 1)


def start(n):
    since = now()
    p = Program(n, f"front/out/{n}.app/Contents/MacOS/{n}", "app", n)
    p.pid = int(wait(n, "ready", since=since, limit=15)[3])
    return p


def ask(line, what, limit=1.5):
    since = now()
    host.do(line)
    hit = wait("host", what, since=since, limit=limit)
    return hit and hit[3]


def bring(app, way="activate"):
    since = now()
    host.do(f"{way} {app.pid}")
    return wait("notification", "activated", app.name, since=since, limit=1), since


def one_try(way):
    """One is the person's and lies over Three, which lies over Two. Two needs the front."""
    for app in (three, one):
        bring(app)
        app.do("activate")
        time.sleep(0.2)
    time.sleep(1.2)  # What was said of the menu is forgotten by then.
    row = {"before": ask("order", "order")}
    came, since = bring(two, way)
    row["came, ms"] = ms(came, since)
    time.sleep(0.03)
    row["during"] = ask("order", "order")
    row["enabled"] = ask("enabled", "enabled")
    pressed = now()
    host.do("choose")
    row["saved, ms"] = ms(wait("Two", "saved", since=pressed, limit=0.4), pressed)
    row["list"] = ask(f"list {two.pid}", "list")
    row["list over"] = wait("host", "list over", since=pressed, limit=1)[3]
    row["after the list"] = ask("order", "order")
    back, since = bring(one)
    row["back, ms"] = ms(back, since)
    time.sleep(0.3)
    row["after"] = ask("order", "order")
    late = wait("notification", "activated", "Two", since=since, limit=0.3)
    row["came again"] = bool(late)
    return row


try:
    host = Program("host", "front/out/host", "host")
    wait("host", "ready", limit=10)
    two, three, one = start("Two"), start("Launcher"), start("One")
    host.do(f"find {two.pid}")
    say(wait("host", "found", limit=3))
    tries = {"activate": [], "quiet": []}
    for _ in range(6):
        for way in tries:
            tries[way].append(one_try(way))
    for way, rows in tries.items():
        tell({"way": way, "tries": rows})
finally:
    finish("quiet")
