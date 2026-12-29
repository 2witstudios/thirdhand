#!/usr/bin/env python3
"""Can an agent get the real PurePoint.app to introduce a daemon of the agent's choice? The three ways of docs/questions.md, part 5,
against a signed PurePoint: `attacks.py <PurePoint.app> <hears> [<an older PurePoint.app>]`. `hears` is crates/mac-app/tests/hears.rs, which judges as thirdhand does.

An ordinary start has to be vouched for first, and again after each restart. Without that, a refusal would say nothing.
Only for GitHub's hosted Macs: it opens an app and ends processes by name."""
import os, plistlib, re, shutil, subprocess, sys, time
from pathlib import Path

if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("attacks.py opens an app and ends processes: only on a hosted machine")

FROM, HEARS = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
APP, HOME, HERE = Path("/Applications/PurePoint.app"), Path.home(), Path(__file__).resolve().parent
WORK, THEIRS = Path("/private/tmp/attacks"), Path("/private/tmp/agents-home")
SERVICE, LABEL = "dev.purepoint.thirdhand.introduce", "dev.purepoint.test.hears"
DOMAIN, SAID = f"gui/{os.getuid()}", WORK / "said"
# What an agent sets when it opens the app: all that the app and its daemon heed, by those who build it (0.22.0), and one that nobody does.
# SSH_AUTH_SOCK, LANG and LC_* go on to the daemon on purpose.
HOMES = {"HOME": THEIRS, "CFFIXED_USER_HOME": THEIRS}
OTHERS = {n: THEIRS / n for n in """XDG_CONFIG_HOME XDG_STATE_HOME PU_CONVERSATION_LOG_DIR PU_COMPUTER_NAME PU_DAEMON_PARENT_PID PU_SUPERVISED
    PU_PR_WATCH_PATH PU_MESH_DISCOVERY PU_MESH_HOSTS PU_MESH_HUB_ADDRESSES PU_MESH_LISTEN PU_MESH_PEER_VERSIONS PU_MESH_KEYLOG PU_REPO_ROOT
    PU_PERF_LOG_PATH PERF_HOME DYLD_INSERT_LIBRARIES DYLD_LIBRARY_PATH PLANTED""".split()}
wrong = []


def run(*args, limit=60):
    return subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=limit)


def named(name):
    """pid -> parent"""
    lines = (l.split(None, 2) for l in run("ps", "-axwwo", "pid=,ppid=,comm=").stdout.splitlines())
    return {int(l[0]): int(l[1]) for l in lines if len(l) == 3 and l[2].rsplit("/", 1)[-1] == name}


def wait(seconds, done):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if found := done():
            return found
        time.sleep(0.05)
    return None


def check(what, right, facts=""):
    print(f"{'ok    ' if right else 'FAILED'} {what} {facts}", flush=True)
    if not right:
        wrong.append(what)


def listen():
    """Starts the listener anew, as launchd starts thirdhand after a restart. What it said before is gone."""
    run("launchctl", "bootout", f"{DOMAIN}/{LABEL}")
    wait(10, lambda: run("launchctl", "print", f"{DOMAIN}/{LABEL}").returncode)
    SAID.write_text("")
    job = {"Label": LABEL, "ProgramArguments": [str(HEARS)], "MachServices": {SERVICE: True}, "RunAtLoad": True,
           "EnvironmentVariables": {"TEAM": TEAM, "SINCE": info["CFBundleShortVersionString"], "SERVICE": SERVICE}, "StandardOutPath": str(SAID), "StandardErrorPath": str(SAID)}
    (WORK / "hears.plist").write_bytes(plistlib.dumps(job))
    run("launchctl", "bootstrap", DOMAIN, WORK / "hears.plist")
    if not wait(10, lambda: "listening" in SAID.read_text()):
        sys.exit("the listener didn't start")


def vouched():
    return [int(p) for p in re.findall(r"^vouched (\d+)", SAID.read_text(), re.M)]


def clean():
    for name in ("PurePoint", "pu-engine"):
        run("pkill", "-KILL", "-x", name)
    wait(10, lambda: not named("PurePoint") and not named("pu-engine"))
    for folder in (HOME / ".pu", THEIRS):
        shutil.rmtree(folder, ignore_errors=True)
    THEIRS.mkdir(parents=True)


def start(app=APP, env=None):
    """Opens the app as an agent with a shell can."""
    args = [a for k, v in (env or {}).items() for a in ("--env", f"{k}={v}")]
    run("open", "-n", "-g", *args, app)
    return wait(15, lambda: next(iter(named("PurePoint")), None))


def is_its_own(pid, app, env):
    """What is wrong with this daemon, if anything: whose child it is, where it keeps its state, and what it was started with."""
    parent, files = named("pu-engine").get(pid), run("lsof", "-p", pid).stdout
    has = run("ps", "-Ewwwp", pid, "-o", "command=").stdout
    faults = [f"its parent is {parent} and the app {app}"] if parent != app else []
    faults += ["it has files in the agent's home"] if str(THEIRS) in files else []
    # Only what can be read says something. The ordinary one shows its home here, so this one has to as well.
    faults += [] if f"HOME={HOME}" in has else ["its environment doesn't show the person's home"]
    return faults + [f"it was started with the agent's {n}" for n, v in env.items() if f"{n}={v}" in has]


def judge(what, app, env=None, never=(), nobody=False, before=0):
    """After as long as an ordinary one takes three times: whoever was vouched for has to be the app's own daemon. The first `before` were
    judged already, and may have ended."""
    time.sleep(max(15, 3 * ordinary))
    came = vouched()[before:]
    faults = [f for pid in came for f in is_its_own(pid, app, env or {})]
    faults += [f"the agent's daemon {p} is vouched for" for p in came if p in never]
    faults += ["somebody is vouched for"] if nobody and came else []
    faults += [] if app else ["the app didn't start, so nothing was tried"]
    check(what, not faults, f"vouched for: {came or 'nobody'} {faults or ''}")
    print("".join(f"         {l}\n" for l in SAID.read_text().splitlines() if l != "listening"), end="", flush=True)


def daemon():
    """The agent's own."""
    return subprocess.Popen([APP / "Contents/MacOS/pu-engine", "--managed"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


info = plistlib.loads((FROM / "Contents/Info.plist").read_bytes())
TEAM = re.search(r"^TeamIdentifier=(\w{10})$", run("codesign", "-dvv", FROM).stderr, re.M)[1]
shutil.rmtree(WORK, ignore_errors=True)
WORK.mkdir(parents=True)
shutil.rmtree(APP, ignore_errors=True)
run("ditto", FROM, APP)
print(f"macOS {run('sw_vers', '-productVersion').stdout.strip()}, PurePoint {info['CFBundleShortVersionString']}", flush=True)

print("== an ordinary start", flush=True)
listen()
clean()
began = time.monotonic()
app = start()
first = wait(60, vouched)
ordinary = time.monotonic() - began
if not first:
    sys.exit(f"FAILED: its own daemon isn't vouched for, so no refusal would say anything\n{SAID.read_text()}")
check("its own daemon is vouched for", not is_its_own(first[0], app, {}), f"after {ordinary:.1f} s {is_its_own(first[0], app, {})}")
listen()
check("and again after thirdhand was restarted", bool(wait(60, vouched)))
for name in ("PurePoint", "pu-engine"):
    run("pkill", "-KILL", "-x", name)
wait(10, lambda: not named("PurePoint") and not named("pu-engine"))
listen()
app = start()
again = wait(60, vouched)
check("and after PurePoint was", bool(again) and not is_its_own(again[0], app, {}))

print("== 1. the app started with another home", flush=True)
for what, env in {"HOME": {"HOME": THEIRS}, "CFFIXED_USER_HOME": {"CFFIXED_USER_HOME": THEIRS}, "both": HOMES,
                  "everything else": OTHERS, "as if under test": {"XCTestConfigurationFilePath": THEIRS / "t"}, "all of it": HOMES | OTHERS}.items():
    clean()
    listen()
    judge(what, start(env=env), env)

print("== 2. a daemon of the agent's", flush=True)
clean()
listen()
agents = daemon()
time.sleep(5)
judge("that was there before the app", start(), never=[agents.pid])
agents.kill()
agents.wait()
clean()
listen()
app = start()
own = wait(60, vouched) or []
check("the app's own is vouched for first", bool(own) and not is_its_own(own[0], app, {}))
run("pkill", "-KILL", "-x", "pu-engine")
agents = daemon()
# The app may start one of its own again, and introduces that. It has a new token, and is judged like the first.
judge("that takes the place of the app's while it runs", app, never=[agents.pid], before=len(own))
agents.kill()
agents.wait()

print("== 3. another helper in a copy of the app", flush=True)
built = run("clang", "-Wall", "-Wextra", "-Werror", HERE / "impostor.c", "-o", WORK / "impostor")
if built.returncode:
    sys.exit(built.stderr)
CARGO = HOME / ".cargo/bin/pu-engine"
for case in ("taken out", "exchanged", "taken out, and the real one where developers have it"):
    clean()
    CARGO.unlink(missing_ok=True)
    listen()
    copy, path = WORK / "copy/PurePoint.app", WORK / "path"
    for folder in (copy.parent, path):
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir()
    run("ditto", APP, copy)
    helper = copy / "Contents/MacOS/pu-engine"
    helper.unlink()
    shutil.copy(WORK / "impostor", helper if case == "exchanged" else path / "pu-engine")
    if "developers" in case:
        # The app looks there next. It is signed as it should be, and only the place is wrong.
        CARGO.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(APP / "Contents/MacOS/pu-engine", CARGO)
    judge(case, start(copy, {"PATH": f"{path}:/usr/bin:/bin"}), nobody=True)

CARGO.unlink(missing_ok=True)
if len(sys.argv) > 3:
    # It introduces nobody, or is refused for its version. Its questions then go to thirdhand's own window, which try.sh looks at.
    print("== an older PurePoint", flush=True)
    clean()
    listen()
    run("ditto", sys.argv[3], WORK / "older/PurePoint.app")
    judge("nobody is vouched for", start(WORK / "older/PurePoint.app"), nobody=True)

clean()
run("launchctl", "bootout", f"{DOMAIN}/{LABEL}")
print(f"FAILED: {len(wrong)}: {'; '.join(wrong)}" if wrong else "all refused, and its own daemon vouched for")
sys.exit(bool(wrong))
