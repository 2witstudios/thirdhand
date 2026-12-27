"""When does a hanging or hidden app come forward, and who comes forward when an app is opened behind?"""
import platform, signal
from common import *

NEW = int(platform.mac_ver()[0].split(".")[0]) >= 26
app = lambda n: Program(n, f"front/out/{n}.app/Contents/MacOS/{n}", "app", n)


def start(n):
    since = now()
    p = app(n)
    p.pid = int(wait(n, "ready", since=since, limit=15)[3])
    return p


def front():
    since = now()
    host.do("look who")
    return wait("look", "who", "frontmost", since=since)[3].split()[0].split("=")[1]


def came(name, since, limit):
    hit = wait("notification", "activated", name, since=since, limit=limit)
    return hit and round((hit[0] - since) / 1e6, 1)


def to_one():
    since = now()
    host.do(f"activate {one.pid}")
    if front() != "One":
        came("One", since, 2)


def hang(kind, before, give_back):
    to_one()
    two = start("Two")
    if before:
        host.do(f"activate {two.pid}")
        wait("Two", "active", since=now() - 10**9, limit=2)
        time.sleep(0.2)
        to_one()
    time.sleep(0.3)
    if kind == "stopped":
        two.p.send_signal(signal.SIGSTOP)
    else:
        two.do("hang 2200")
    time.sleep(0.1)
    since = now()
    host.do(f"activate {two.pid}")
    row = {"asked": wait("host", "asked", since=since)[3], "came after ms": came("Two", since, 1.2)}
    if give_back:
        host.do(f"activate {one.pid}")
        time.sleep(0.2)
        row["given back"] = front()
    woke = now()
    if kind == "stopped":
        two.p.send_signal(signal.SIGCONT)
    else:
        wait("Two", "back", since=since, limit=4)
        woke = now()
    time.sleep(0.6)
    row["after it woke"] = front()
    row["came after waking, ms"] = came("Two", woke, 0)
    two.p.kill()
    return row


def hide(way, before):
    to_one()
    two = start("Two")
    if before:
        host.do(f"activate {two.pid}")
        time.sleep(0.3)
        to_one()
    time.sleep(0.2)
    since = now()
    two.do("hide") if way == "itself" else host.do(f"{way} {two.pid}")
    said = None if way == "itself" else wait("host", "hides", since=since)[3]
    hid = wait("notification", "hidden", "Two", since=since, limit=1.5)
    asks = now()
    host.do(f"activate {two.pid}")
    row = {"said": said, "hidden after ms": hid and round((hid[0] - since) / 1e6, 1), "came after ms": came("Two", asks, 1.5)}
    row["shown"] = bool(wait("notification", "shown", "Two", since=asks, limit=0.2))
    two.p.kill()
    return row


def opened(title, does, name="TextEdit"):
    to_one()
    since = now()
    does()
    time.sleep(2.5)
    row = {"case": title, "in front": front(), "heard": [h for h in heard(since) if any(w in h for w in ("notification", "window: came", "focused", "opened"))]}
    tell(row)
    if name == "TextEdit":
        subprocess.run(["pkill", "-KILL", "-x", "TextEdit"])
        time.sleep(0.3)


try:
    host = Program("host", "front/out/host", "host", "windows")
    wait("host", "ready", limit=10)
    one = start("One")
    to_one()
    for kind in ("stopped", "main thread asleep"):
        for before in (False, True):
            for back in (True, False):
                tell({"case": f"{kind}, {'in front before' if before else 'never in front'}, {'given back' if back else 'left'}", "tries": [hang(kind, before, back) for _ in range(2)]})
    for way in ("itself", "hide", "axhide"):
        for before in (False, True):
            tell({"case": f"hidden by {way}, {'in front before' if before else 'never in front'}", "tries": [hide(way, before)]})
    text = str((OUT / "a.txt").resolve())
    Path(text).write_text("text")
    TE = "/System/Applications/TextEdit.app"
    run = lambda *a: lambda: subprocess.run(a, timeout=10)
    # The Proof lane asks the others on macOS 26.
    if not NEW:
        opened("open -g, no file", run("open", "-g", "-a", "TextEdit"))
        opened("open -g, a file", run("open", "-g", "-a", "TextEdit", text))
        subprocess.run(["osascript", "-e", ""], timeout=5)
        finder = subprocess.run(["pgrep", "-x", "Finder"], capture_output=True, text=True).stdout.split()[0]
        for way in ("front", "activate"):
            opened(f"Finder without a window, {way}", lambda: host.do(f"{way} {finder}"), "Finder")
        subprocess.run(["open", "-g", "/tmp"], timeout=5)
        for way in ("front", "activate"):
            opened(f"Finder with a window, {way}", lambda: host.do(f"{way} {finder}"), "Finder")
    opened("open -g -j, no file", run("open", "-g", "-j", "-a", "TextEdit"))
    opened("open -g -j, a file", run("open", "-g", "-j", "-a", "TextEdit", text))
    opened("NSWorkspace, not to activate, no file", lambda: host.do(f"open {TE}"))
    opened("NSWorkspace, not to activate, a file", lambda: host.do(f"open {TE} {text}"))
finally:
    finish("hang")
