"""File > Save is enabled only in front. What makes accessibility keep an old answer about that, and when does pressing work?"""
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


def press():
    since = now()
    host.do("choose")
    said = wait("host", "chosen", since=since, limit=1)
    return {"said": said and said[3], "saved": bool(wait("Two", "saved", since=since, limit=0.4))}


def ready():
    """One in front, and nothing asked of the menu for longer than an answer is kept."""
    to(one)
    time.sleep(1.6)


def touched(what):
    """Something else is asked from behind. Is the first word in front already an old one?"""
    ready()
    if what:
        since = now()
        host.do(f"touch {what}")
        wait("host", "touched", since=since, limit=1)
    to(two)
    time.sleep(0.05)
    return {"enabled": asked(), **press()}


def unasked(after):
    """Pressed this long after coming forward, with no question before."""
    ready()
    to(two)
    time.sleep(after)
    return press()


def waited(gap):
    """Asked from behind, the front only this long after, then asked and pressed at once."""
    ready()
    asked()
    time.sleep(gap)
    to(two)
    time.sleep(0.02)
    return {"enabled": asked(), **press()}


def stays(gap):
    """Asked in front, gone back, and asked again this long after the first question."""
    ready()
    to(two)
    time.sleep(0.1)
    first = asked()
    since = time.monotonic()
    to(one)
    time.sleep(max(0, gap - (time.monotonic() - since)))
    return {"in front": first, "enabled": asked(), **press()}


try:
    host = Program("host", "front/out/host", "host")
    wait("host", "ready", limit=10)
    one, two = start("One"), start("Two")
    host.do(f"find {two.pid}")
    say(wait("host", "found", limit=3))
    for does, over in (
        (touched, ("", "AXTitle", "AXChildren", "AXEnabled")),
        (unasked, (0, 0.03, 0.1, 0.3, 1.2)),
        (waited, (0.5, 0.9, 1.0, 1.1)),
        (stays, (0.2, 0.8, 1.1)),
    ):
        for x in over:
            tell({"does": does.__name__, "with": x, "tries": [does(x) for _ in range(3)]})
finally:
    finish("menus")
