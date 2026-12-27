"""File > Save is enabled only in front. How long after the app came forward does accessibility say so, and does it work before that? And after it went back?"""
from common import *

ms = lambda a, b: a and round((a[0] - b) / 1e6, 1)


def start(n):
    since = now()
    p = Program(n, f"front/out/{n}.app/Contents/MacOS/{n}", "app", n)
    p.pid = int(wait(n, "ready", since=since, limit=15)[3])
    return p


def to(app):
    since = now()
    host.do(f"activate {app.pid}")
    return wait("notification", "activated", app.name, since=since, limit=1)


def asked(limit=1.0):
    since = now()
    host.do("enabled")
    return wait("host", "enabled", since=since, limit=limit)[3]


def forward(before, does):
    """The front to Two, with its menu asked about just before or not for a while."""
    to(one)
    time.sleep(1.6)
    if before:
        first = now()
        asked()
    came = to(two)
    since = now()
    host.do(does)
    if does == "poll":
        hit = wait("host", "now enabled", since=since, limit=3)
        return {"enabled after coming forward, ms": ms(hit, came[0]), "after the first question, ms": before and ms(hit, first)}
    hit = wait("Two", "saved", since=since, limit=0.5)
    said = next((l[3] for l in lines if l[0] > since and l[2] == "chosen"), "")
    return {"saved after coming forward, ms": ms(hit, came[0]), "said": said}


def back(question):
    """The front back to One, and Save chosen from behind at once."""
    to(one)
    time.sleep(1.6)
    to(two)
    if question:
        time.sleep(1.2)
        asked()
    to(one)
    since = now()
    says = asked()
    host.do("choose")
    return {"enabled": says, "saved": bool(wait("Two", "saved", since=since, limit=0.5))}


try:
    host = Program("host", "front/out/host", "host")
    wait("host", "ready", limit=10)
    one, two = start("One"), start("Two")
    host.do(f"find {two.pid}")
    say(wait("host", "found", limit=3))
    for does in ("poll", "choose", f"keys {two.pid}"):
        for before in (True, False):
            tell({"does": does.split()[0], "asked just before it came": before, "tries": [forward(before, does) for _ in range(4)]})
    for question in (True, False):
        tell({"does": "choose, just back behind", "asked while in front": question, "tries": [back(question) for _ in range(4)]})
finally:
    finish("menus")
