"""What macOS announces of a window, a dialog, a system question, a sleeping display and a locked screen, and how late.
A window list read every few milliseconds says when it really was on the screen."""
import shutil
from common import *


def scene(title, does, settle):
    since = now()
    does()
    time.sleep(settle)
    seen = look(host, title.replace(" ", "-"))
    tell({"case": title, "heard": heard(since)[:40], "seen": seen})


def asks(title, does, over, settle=4):
    for n in range(2):
        scene(f"{title} {n + 1}", does, settle)
        over()
        time.sleep(1.2)


def start_and_leave(*a):
    subprocess.Popen(a, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


kill = lambda *names: [subprocess.run(["sudo", "pkill", "-KILL", "-x", n]) for n in names]

try:
    host = Program("host", "front/out/host", "host", "windows")
    wait("host", "ready", limit=10)
    one = Program("One", "front/out/One.app/Contents/MacOS/One", "app", "One")
    pid = wait("One", "ready", limit=15)[3]
    host.do(f"listen {pid}")
    host.do(f"activate {pid}")
    time.sleep(1)

    for what, settle in (("window", 0.8), ("alert", 0.9), ("sheet", 1.2), ("files", 2.3)):
        late, first = {}, None
        for _ in range(8 if what != "files" else 3):
            since = now()
            one.do(what)
            time.sleep(settle)
            on = wait("window", "came", since=since, limit=0)
            if first is None:
                first = heard(since)
            for name in {l[2] for l in lines if l[0] > since and l[1] == "event"}:
                late.setdefault(name, []).append(round((wait("event", name, since=since, limit=0)[0] - (on[0] if on else since)) / 1e6, 1))
        tell({"case": what, "ms from the window on the screen to the event": late, "the first time": first})

    def downloaded():
        q = Path("/tmp/Downloaded.app")
        shutil.rmtree(q, ignore_errors=True)
        shutil.copytree("front/out/Launcher.app", q)
        subprocess.run(["xattr", "-w", "com.apple.quarantine", "0081;00000000;Test;", str(q)], check=True)
        start_and_leave("open", str(q))
    asks("a downloaded app", downloaded, lambda: kill("CoreServicesUIAgent"))
    scene("CFUserNotification", lambda: host.do("question"), 3)
    asks("administrator", lambda: start_and_leave("osascript", "-e", 'do shell script "true" with administrator privileges'), lambda: kill("osascript", "SecurityAgent", "authorizationhost"))
    subprocess.run(["screencapture", "-x", OUT / "desk.png"], timeout=10)

    scene("displays sleep", lambda: subprocess.run(["pmset", "displaysleepnow"]), 3)
    scene("displays wake", lambda: subprocess.run(["caffeinate", "-u", "-t", "1"]), 2)
    # Last: nobody here can unlock it.
    scene("locked", lambda: host.do("lock"), 4)
finally:
    finish("desk")
