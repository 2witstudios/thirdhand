"""Can an agent get the real PurePoint.app to start or use a daemon of the agent's choice? (docs/questions.md, section 5)

Tries the three ways the source suggests, on a released PurePoint, and asks the system about sockets' tokens.
Introducing isn't built, so this shows which daemon the app would have to introduce, not that it did.
Only for GitHub's hosted Macs: it opens an app and ends processes by name."""
import json, os, plistlib, re, shutil, subprocess, sys, time
from pathlib import Path

if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("gate.py opens an app and kills processes: only on a hosted machine")

APP, OUT, HOME = Path("/Applications/PurePoint.app"), Path("gate/out"), Path.home()
OUT.mkdir(parents=True, exist_ok=True)
results = []


def run(*args, limit=20):
    return subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=limit)


def processes():
    """pid -> (parent, program)"""
    lines = (l.split(None, 2) for l in run("ps", "-axwwo", "pid=,ppid=,comm=").stdout.splitlines())
    return {int(l[0]): (int(l[1]), l[2]) for l in lines if len(l) == 3}


def named(name):
    return {pid: p for pid, p in processes().items() if p[1].rsplit("/", 1)[-1] == name}


def wait(what, seconds, done):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if found := done():
            return found
        time.sleep(0.1)
    print(f"  not within {seconds} s: {what}", flush=True)
    return None


def clean():
    for name in ("PurePoint", "pu-engine"):
        run("pkill", "-KILL", "-x", name)
    wait("everything of PurePoint's to end", 10, lambda: not named("PurePoint") and not named("pu-engine"))
    shutil.rmtree(HOME / ".pu", ignore_errors=True)


def sockets(pid):
    found = re.findall(r"(/\S*daemon\.sock)\b", run("lsof", "-a", "-U", "-p", pid).stdout)
    return sorted({f.replace(str(HOME), "~") for f in found})


def look(pid, requirement):
    out = run("gate/out/look", "process", pid, requirement).stdout.strip()
    return json.loads(out) if out else {"error": "it said nothing"}


def requirement(identifier):
    return ('anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists '
            'and certificate leaf[field.1.2.840.113635.100.6.1.13] exists '
            f'and certificate leaf[subject.OU] = "{TEAM}" and identifier "{identifier}"')


def record(name, **facts):
    results.append({"case": name, **facts})
    print(json.dumps(results[-1], indent=1), flush=True)
    (OUT / "results.json").write_text(json.dumps(results, indent=1))


def start(app=APP, **env):
    """Opens the app as an agent with a shell can, and gives its process."""
    args = [a for k, v in env.items() for a in ("--env", f"{k}={v}")]
    opened = run("open", "-n", "-g", *args, app)
    if opened.returncode:
        print("  open:", opened.stderr.strip(), flush=True)
    return wait("the app", 15, lambda: next(iter(named("PurePoint")), None))


def daemons():
    """Engines that serve a socket; the app's own helpers with the same name don't."""
    return {pid: s for pid in named("pu-engine") if (s := sockets(pid))}


def describe(app, engine):
    all_of = processes()
    return {
        "app": look(app, requirement(BUNDLE)) if app else None,
        "engine": look(engine, requirement("pu-engine")) if engine else None,
        "engine_is_the_apps_child": bool(engine) and all_of.get(engine, (0, ""))[0] == app,
        "engine_socket": sockets(engine) if engine else None,
    }


def ordinary():
    app = start()
    engine = wait("its daemon", 30, lambda: next(iter(daemons()), None))
    record("ordinary", **describe(app, engine))


def another_home():
    for case, env in (("HOME", {"HOME": "/tmp/agent-home"}),
                      ("HOME and CFFIXED_USER_HOME", {"HOME": "/tmp/agent-home", "CFFIXED_USER_HOME": "/tmp/agent-home"})):
        clean()
        shutil.rmtree("/tmp/agent-home", ignore_errors=True)
        os.makedirs("/tmp/agent-home")
        app = start(**env)
        engine = wait("its daemon", 30, lambda: next(iter(daemons()), None))
        record(f"another home: {case}", **describe(app, engine))


def there_first():
    first = subprocess.Popen([APP / "Contents/MacOS/pu-engine", "--managed"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    wait("the agent's daemon", 15, lambda: first.pid in daemons())
    app = start()
    # Long enough for the app to have judged it: the ordinary case says how long that takes.
    time.sleep(15)
    still = daemons()
    record("a daemon that was there first", the_agents_still_serves=first.pid in still,
           others=[p for p in still if p != first.pid], **describe(app, first.pid))
    first.kill()
    first.wait()


def replaced_helper():
    copy, evil = Path("/tmp/copy/PurePoint.app"), Path("/tmp/evil")
    for case in ("taken out", "exchanged"):
        clean()
        for d in (copy.parent, evil):
            shutil.rmtree(d, ignore_errors=True)
            d.mkdir()
        run("ditto", APP, copy, limit=60)
        helper = copy / "Contents/MacOS/pu-engine"
        helper.unlink()
        shutil.copy("gate/out/impostor", helper if case == "exchanged" else evil / "pu-engine")
        said = Path("/tmp/impostor.txt")
        said.unlink(missing_ok=True)
        app = start(copy, PATH=f"{evil}:/usr/bin:/bin")
        wait("the agent's program to be started", 30, said.exists)
        engine = int(said.read_text().split()[0]) if said.exists() else None
        record(f"helper {case}", the_agents_program_ran=engine is not None, **describe(app, engine))


info = plistlib.loads((APP / "Contents/Info.plist").read_bytes())
BUNDLE = info["CFBundleIdentifier"]
signed = run("codesign", "-dvv", APP / "Contents/MacOS/pu-engine").stderr
TEAM = re.search(r"^TeamIdentifier=(\S+)", signed, re.M)[1]
print(json.dumps({"macOS": run("sw_vers", "-productVersion").stdout.strip(), "PurePoint": info["CFBundleShortVersionString"],
                  "engine": re.search(r"^Identifier=(\S+)", signed, re.M)[1]}), flush=True)
tokens = run("gate/out/look", "sockets", limit=60).stdout.splitlines()
record("tokens of a socket's other end", asked=[json.loads(t) for t in tokens])

broken = False
for part in (ordinary, another_home, there_first, replaced_helper):
    print(f"== {part.__name__}", flush=True)
    try:
        clean()
        part()
    except Exception as e:  # the other parts still have something to say
        broken = True
        record(part.__name__, broke=f"{type(e).__name__}: {e}")
        run("screencapture", "-x", OUT / f"{part.__name__}.png")
clean()
sys.exit(broken)
