"""An app was asked to come forward while it hung. Once it answers again, does it still come, and how soon? Can asking for another take it back?"""
import signal
from common import *


def start(n):
    since = now()
    p = Program(n, f"front/out/{n}.app/Contents/MacOS/{n}", "app", n)
    p.pid = int(wait(n, "ready", since=since, limit=15)[3])
    return p


def to_one():
    since = now()
    host.do(f"activate {one.pid}")
    wait("notification", "activated", "One", since=since, limit=1)


def late(ask, kind, back):
    to_one()
    two = start("Two")
    to_one()
    time.sleep(0.3)
    if kind == "stopped":
        two.p.send_signal(signal.SIGSTOP)
    else:
        two.do("hang 1500")
    time.sleep(0.1)
    since = now()
    host.do(f"{ask} {two.pid}")
    asked = wait("host", "asked", since=since)[3]
    early = wait("notification", "activated", "Two", since=since, limit=0.6)
    for _ in range(back):
        host.do(f"activate {one.pid}")
        time.sleep(0.05)
    asks = now()
    host.do(f"answers {two.pid}")
    time.sleep(0.05)
    if kind == "stopped":
        two.p.send_signal(signal.SIGCONT)
    hit = wait("host", "answered", "Two", since=asks, limit=5)
    came = wait("notification", "activated", "Two", since=asks, limit=1.5)
    two.p.kill()
    ms = lambda a, b: round((a[0] - b) / 1e6, 1)
    return {"asked": asked, "came while hung, ms": early and ms(early, since), "came after its first answer, ms": came and hit and ms(came, hit[0]), "answered": bool(hit)}


try:
    host = Program("host", "front/out/host", "host", sys.argv[1])
    wait("host", "ready", limit=10)
    one = start("One")
    for kind in ("stopped", "main thread asleep"):
        for ask in ("front", "activate"):
            for back in (0, 2):
                tell({"host": sys.argv[1], "asked by": ask, "it was": kind, "asked for the old app after": back, "tries": [late(ask, kind, back) for _ in range(3)]})
finally:
    finish(f"late-{sys.argv[1]}")
