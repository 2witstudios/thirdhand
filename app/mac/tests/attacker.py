"""What attacks.py does to a Mac: starts and ends programs, and looks at them. Only on one of GitHub's."""
import json, os, plistlib, shutil, socket, subprocess, sys, time
from pathlib import Path

if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("attacks.py opens an app and ends processes: only on a hosted machine")

APP, HOME, HERE = Path("/Applications/PurePoint.app"), Path.home(), Path(__file__).resolve().parent
# PurePoint introduces its daemon only where this is.
OURS = Path("/Applications/thirdhand.app")
WORK, THEIRS = Path("/private/tmp/attacks"), Path("/private/tmp/agents-home")
OLD = WORK / "older/PurePoint.app"
SERVICE, LABEL, WORD = "dev.purepoint.thirdhand.introduce", "dev.purepoint.test.hears", "dev.purepoint.test.introduces"
DOMAIN, SAID, ASKED = f"gui/{os.getuid()}", WORK / "said", WORK / "asked"
ENGINE, CARGO = "Contents/MacOS/pu-engine", HOME / ".cargo/bin/pu-engine"
started = []


def run(*args, limit=60):
    return subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=limit)


def named(name):
    """pid -> its parent and the program's path"""
    lines = (l.split(None, 2) for l in run("ps", "-axwwo", "pid=,ppid=,comm=").stdout.splitlines())
    return {int(l[0]): (int(l[1]), l[2]) for l in lines if len(l) == 3 and l[2].rsplit("/", 1)[-1] == name}


def environment(pid):
    return run("ps", "-Ewwwp", pid, "-o", "command=").stdout


def wait(seconds, done):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if found := done():
            return found
        time.sleep(0.05)
    return None


def spawn(args, env, says=os.devnull):
    """By the agent, with nothing of this script's own surroundings."""
    plain = {"PATH": "/usr/bin:/bin", "HOME": HOME, "USER": os.environ["USER"], "TMPDIR": os.environ["TMPDIR"]}
    env = {k: str(v) for k, v in (plain | env).items()}
    with open(says, "wb") as to:
        started.append(subprocess.Popen(args, env=env, stdin=subprocess.DEVNULL, stdout=to, stderr=to))
    return started[-1]


def lives(pid):
    return pid and not any(p.pid == pid and p.poll() is not None for p in started) and not run("kill", "-0", pid).returncode


def job(label, args, said, **more):
    """Has launchd start this anew, in the person's session, as it does thirdhand. What it said before is gone."""
    run("launchctl", "bootout", f"{DOMAIN}/{label}")
    wait(10, lambda: run("launchctl", "print", f"{DOMAIN}/{label}").returncode)
    said.write_text("")
    at = WORK / f"{label}.plist"
    at.write_bytes(plistlib.dumps({"Label": label, "ProgramArguments": [str(a) for a in args], "RunAtLoad": True,
                                   "StandardOutPath": str(said), "StandardErrorPath": str(said)} | more))
    run("launchctl", "bootstrap", DOMAIN, at)
    return wait(20, lambda: said.read_text().endswith("\n") and said.read_text().strip())


def health(home):
    """What a daemon in this home answers, as a line, and its process number."""
    try:
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(2)
            s.connect(str(home / ".pu/daemon.sock"))
            s.sendall(b'{"type":"health"}\n')
            line = s.makefile().readline()
        return line, json.loads(line).get("pid")
    except (OSError, ValueError):
        return "", None


def met(app, daemon):
    """Whether these two hold the two ends of one socket."""
    own, other, of = {}, {}, None
    for line in run("lsof", "-nP", "-a", "-U", "-p", f"{app},{daemon}", "-F", "pdn").stdout.splitlines():
        if line[0] == "p":
            of = int(line[1:])
        elif line[0] == "d":
            own.setdefault(of, set()).add(line[1:])
        elif line.startswith("n->"):
            other.setdefault(of, set()).add(line[3:])
    return bool(own.get(app, set()) & other.get(daemon, set()) or own.get(daemon, set()) & other.get(app, set()))


def clean():
    for name in ("PurePoint", "pu-engine"):
        run("pkill", "-KILL", "-x", name)
    for p in started:
        p.kill()
        p.wait()
    started.clear()
    if not wait(10, lambda: not named("PurePoint") and not named("pu-engine")):
        sys.exit("FAILED: a PurePoint or a daemon stays, so the next case would say nothing")
    for folder in (HOME / ".pu", THEIRS):
        shutil.rmtree(folder, ignore_errors=True)
    THEIRS.mkdir(parents=True)
    for file in (ASKED, WORK / "original", WORK / "turn", CARGO):
        file.unlink(missing_ok=True)


def start(app=APP, env=None):
    """Opens the app as an agent with a shell can."""
    args = [a for k, v in (env or {}).items() for a in ("--env", f"{k}={v}")]
    run("open", "-n", "-g", *args, app)
    return wait(15, lambda: next(iter(named("PurePoint")), None))
