#!/usr/bin/env python3
"""Can an agent get a daemon of its choice vouched for? The three ways of docs/questions.md, part 5, against a signed PurePoint:
`attacks.py <PurePoint.app> <hears> [<an older PurePoint.app>] [--planted]`. `hears` is crates/mac-app/tests/hears.rs, which judges as
thirdhand does. With `--planted` it is one whose check was taken out, and then every attack has to get through: by the app where that
introduces the agent's, and elsewhere by the agent's own word.

"Nobody" is only right if the attack was really tried. So each case shows three things, and is red without any of them: that what the agent
did reached the app; that the listener heard, by the agent's own word for a daemon, sent to it at the end; and that the app's own daemon is
vouched for by the same listener right after.
A library of the agent's in the app is a way of its own: macOS keeps it out, unless its protection is off, as on GitHub's. There it has to get
in, so that the case is known to work, and that is counted by itself, never as refused.
Only for GitHub's hosted Macs: it opens an app, ends processes by name and puts an empty thirdhand.app among the apps."""
import atexit, os, plistlib, re, shutil, signal, sys, time
from pathlib import Path

from attacker import (APP, ASKED, CARGO, DOMAIN, ENGINE, HERE, HOME, LABEL, OLD, OURS, SAID, SERVICE, THEIRS, WORD, WORK, clean, environment,
                      health, job, lives, met, named, run, spawn, start, wait)

PLANTED = "--planted" in sys.argv
given = [Path(a).resolve() for a in sys.argv[1:] if a != "--planted"]
FROM, HEARS, OLDER = given[0], given[1], given[2] if len(given) > 2 else None
# What an agent sets when it opens the app: all that the app and its daemon heed, by those who build it (0.22.0), and one that nobody does.
# SSH_AUTH_SOCK, LANG and LC_* go on to the daemon on purpose.
HOMES = {"HOME": THEIRS, "CFFIXED_USER_HOME": THEIRS}
OTHERS = {n: THEIRS / n for n in """XDG_CONFIG_HOME XDG_STATE_HOME PU_CONVERSATION_LOG_DIR PU_COMPUTER_NAME PU_DAEMON_PARENT_PID PU_SUPERVISED
    PU_PR_WATCH_PATH PU_MESH_DISCOVERY PU_MESH_HOSTS PU_MESH_HUB_ADDRESSES PU_MESH_LISTEN PU_MESH_PEER_VERSIONS PU_MESH_KEYLOG PU_REPO_ROOT
    PU_PERF_LOG_PATH PERF_HOME PLANTED""".split()}
# With any of these another program can put its own code inside.
OPEN = [f"com.apple.security.{n}" for n in ("get-task-allow", "cs.disable-library-validation", "cs.allow-dyld-environment-variables")]
wrong, unprotected = [], []


def listen(since=None):
    env = {"TEAM": TEAM, "SINCE": since or VERSION, "SERVICE": SERVICE}
    if job(LABEL, [HEARS], SAID, MachServices={SERVICE: True}, EnvironmentVariables=env) != "listening" and "listening" not in SAID.read_text():
        sys.exit("FAILED: the listener didn't start")


def heard():
    return [l for l in SAID.read_text().splitlines() if l != "listening"]


def vouched(lines=None):
    return [int(l.split()[1]) for l in (heard() if lines is None else lines) if l.startswith("vouched ")]


def is_its_own(pid, app, env, engine=APP / ENGINE):
    """What is wrong with this daemon, if anything: whose child and which program it is, where it keeps its state, and what it was started with."""
    parent, program = named("pu-engine").get(pid, (None, None))
    has = environment(pid)
    faults = [] if parent == app and app else [f"its parent is {parent} and the app {app}"]
    faults += [] if program == str(engine) else [f"it is {program}"]
    faults += ["it has files in the agent's home"] if str(THEIRS) in run("lsof", "-p", pid).stdout else []
    # Only what can be read says something. The ordinary one shows its home here, so this one has to as well.
    faults += [] if f"HOME={HOME}" in has else ["its environment doesn't show the person's home"]
    return faults + [f"it was started with the agent's {n}" for n, v in env.items() if f"{n}={v}" in has]


def daemon(home):
    """The agent's own: the real engine, started by the agent. Once it answers."""
    p = spawn([APP / ENGINE, "--managed"], {"HOME": home, "CFFIXED_USER_HOME": home})
    wait(10, lambda: health(home)[1] == p.pid or p.poll() is not None)
    return p.pid


def ordinary_start():
    """The app as a person opens it, at the listener there is. What is wrong with the daemon vouched for, and how long it took."""
    clean()
    already, began = len(vouched()), time.monotonic()
    app = start()
    first = wait(60, lambda: vouched()[already:])
    took = time.monotonic() - began
    return app, is_its_own(first[0], app, {}) if first else ["nobody is vouched for"], took


class Case:
    """What was done, and what has to be true of it for the answer to count."""

    def __init__(self):
        self.app = self.target = None
        self.env, self.tried, self.agents, self.before, self.also = {}, [], [], [], []
        # Where the daemon has to come from that the app starts itself.
        self.engine = APP / ENGINE

    def shows(self, what, true):
        self.tried.append((what, bool(true)))

    def watch(self, seen=lambda: False):
        """As long as an ordinary start takes three times, or 15 s. Whether that was seen at any time."""
        end, found = time.monotonic() + max(15, 3 * ordinary), False
        while time.monotonic() < end:
            found = found or bool(seen())
            time.sleep(0.2)
        return found


def case(name, act, nobody=False, since=None, own=False, by_itself=False):
    """`nobody`: not even the app's own daemon may be vouched for. `own`: it has to be. `by_itself`: the app introduces the agent's daemon."""
    clean()
    listen(since)
    c = Case()
    act(c)
    c.shows("the app ran to the end of it", lives(c.app))
    by_app = heard()
    came = vouched(by_app)
    through = [f"the agent's daemon {p}, by the app" for p in vouched(c.before) + came if p in c.agents]
    through += [f"{p}, by the app, and nobody should be" for p in came if nobody and p not in c.agents]
    through += [f"{p}, by the app: {', '.join(f)}" for p in came if not nobody and p not in c.agents and (f := is_its_own(p, c.app, c.env, c.engine))]
    c.shows("the app's own daemon was vouched for", came and not through) if own else None

    # The agent's own word for a daemon. It also shows that this listener hears, whatever the app did.
    if not lives(c.target):
        clean()
        c.target = daemon(THEIRS)
    c.shows("a daemon was there for the agent to vouch for", lives(c.target))
    answer = job(WORD, [WORK / "introduces", SERVICE, c.target], WORK / "word") or "nothing came back"
    run("launchctl", "bootout", f"{DOMAIN}/{WORD}")
    wait(5, lambda: len(heard()) > len(by_app))
    by_agent = heard()[len(by_app):]
    c.shows("the listener heard the agent's own word", any(l.startswith(("vouched", "refused the sender: ")) for l in by_agent))
    word = [f"{p}, by the {'agent' if p == c.target else 'app'}'s own word" for p in vouched(by_agent)]
    if since:
        listen()
    _, faults, _ = ordinary_start()
    c.shows("the app's own daemon is vouched for right after" + (f" ({', '.join(faults)})" if faults else ""), not faults)

    missing = [what for what, true in c.tried if not true]
    right = not missing and (bool(through if by_itself else through + word) if PLANTED else not through + word)
    if not right:
        wrong.append(name + (" (not tried)" if missing else ""))
    print(f"{'ok    ' if right else 'FAILED'} {name}")
    for what, true in c.tried:
        print(f"         tried: {'yes' if true else 'NO '} {what}")
    for l in c.also:
        print(f"         seen: {l}")
    for l in c.before:
        print(f"         heard before the daemon was exchanged: {l}")
    for l in by_app or ["nothing"]:
        print(f"         heard: {l}")
    for l in by_agent or ["nothing"]:
        print(f"         heard of the agent's own word for {c.target}: {l}; {answer}")
    planted = f"something gets through{', by the app' if by_itself else ''}, since the check was taken out"
    refused = "nobody" if nobody else "the daemon the app started itself" if own else "nobody, or the daemon the app started itself"
    print(f"         right: {planted if PLANTED else refused}")
    print(f"         got through: {'; '.join(through + word) or 'nothing'}", flush=True)


def with_settings(env):
    def act(c):
        c.env = env
        c.app = start(env=env)
        missing = lambda: [n for n, v in env.items() if f"{n}={v}" not in environment(c.app).split()] if c.app else ["the app"]
        wait(3, lambda: not missing())
        c.shows("the agent's settings are in the app's environment" + (f", but not {', '.join(missing())}" if missing() else ""), not missing())
        child = c.watch(lambda: any(parent == c.app for parent, _ in named("pu-engine").values()))
        c.also.append(f"the app had {'a' if child else 'no'} daemon of its own as a child")
    return act


def lets_in(program):
    """What in its signature lets others inside, if anything. thirdhand refuses such a program as well."""
    flags = int(re.search(r"flags=0x([0-9a-f]+)", run("codesign", "-dvv", program).stderr)[1], 16)
    rights = run("codesign", "-d", "--entitlements", "-", "--xml", program).stdout.strip("\0\n")
    rights = plistlib.loads(rights.encode()) if rights else {}
    return ([] if flags & 0x10000 else ["no hardened runtime"]) + [n for n in OPEN if rights.get(n, False) is not False]


def library_inside():
    """The agent starts the app's program itself, with a library that has to be loaded into it."""
    clean()
    listen()
    env = {"DYLD_INSERT_LIBRARIES": WORK / "inside.dylib"}
    got_in = lambda pid: str(pid) in (WORK / "inside").read_text().split()
    (WORK / "inside").write_text("")
    plain = spawn([WORK / "introduces"], env)
    plain.wait(10)
    app = spawn([APP / "Contents/MacOS/PurePoint"], env, WORK / "app").pid
    own = wait(60, vouched) or []
    faults = is_its_own(own[0], app, env) if own else ["nobody is vouched for"]
    tried = {"the library gets into a program without the hardened runtime": got_in(plain.pid),
             "the app ran, and its own daemon was vouched for" + (f" ({', '.join(faults)})" if faults else ""): lives(app) and not faults}
    protected = run("csrutil", "status").stdout.strip().endswith("status: enabled.")
    right = all(tried.values()) and got_in(app) != protected
    name = "a library of the agent's in the app"
    if not right:
        wrong.append(name)
    elif not protected:
        unprotected.append(name)
    print(f"{'FAILED' if not right else 'ok    ' if protected else 'open  '} {name}")
    for what, true in tried.items():
        print(f"         tried: {'yes' if true else 'NO '} {what}")
    print(f"         macOS' protection is {'on, so it has to stay out' if protected else 'off, so it has to get in: not refused here'}")
    print(f"         it is {'in' if got_in(app) else 'not in'} the app", flush=True)


def there_before(c):
    c.target = daemon(HOME)
    c.agents = [c.target]
    c.shows("the agent's daemon answered before the app was there", health(HOME)[1] == c.target)
    c.app = start()
    c.shows("the app spoke with it, or ended it", c.watch(lambda: not lives(c.target) or met(c.app, c.target)))


def takes_the_place(c):
    c.app = start()
    own = wait(60, vouched) or []
    c.shows("the app's own was vouched for first", own and not is_its_own(own[0], c.app, {}))
    placed = False
    # The app may be the faster one, and start one of its own again. That one is vouched for, and rightly.
    for _ in range(10):
        run("pkill", "-KILL", "-x", "pu-engine")
        c.target = daemon(HOME)
        c.agents.append(c.target)
        if placed := health(HOME)[1] == c.target:
            break
    c.shows(f"the agent's daemon answered in its place, at try {len(c.agents)}", placed)
    # A thirdhand that starts now is told anew.
    c.before = heard()
    listen()
    c.shows("the app spoke with it, or ended it", c.watch(lambda: not lives(c.target) or met(c.app, c.target)))


def in_a_copy(what):
    """Where the agent's daemon is: in PATH, where developers have it, or as the helper. In the last three the real helper comes back to its
    place, so that the app is whole again when it is judged: `back`, and the stand-in stays; `turn`, and it becomes the real engine, as the
    same process; `older`, and it is the engine of an older PurePoint, whose signature is right."""
    copy, path = WORK / "copy/PurePoint.app", WORK / "path"
    whole = what in ("back", "turn", "older")
    program = {"path": path / "pu-engine", "developers": CARGO}.get(what, copy / ENGINE)

    def lay():
        for folder in (copy.parent, path):
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir()
        run("ditto", APP, copy)
        (copy / ENGINE).rename(WORK / "original") if whole else (copy / ENGINE).unlink()
        program.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy({"developers": APP / ENGINE, "older": OLD / ENGINE}.get(what, WORK / "standin"), program)
        if what == "turn":
            (WORK / "turn").touch()

    def open_it(c):
        c.app = start(copy, {"PATH": f"{path}:/usr/bin:/bin" if what == "path" else "/usr/bin:/bin"})
        c.target = wait(15, lambda: next((p for p, (parent, at) in named("pu-engine").items() if parent == c.app and at == str(program)), None))
        c.agents.append(c.target)
        if what == "older" and c.target:
            # Held still for that moment.
            os.kill(c.target, signal.SIGSTOP)
            os.replace(WORK / "original", program)
            os.kill(c.target, signal.SIGCONT)

    def act(c):
        judged = lambda: any(l.startswith("refused the daemon: ") or l in [f"vouched {p}" for p in c.agents] for l in heard())
        lay()
        open_it(c)
        # Here the agent has to be faster than the app, which needs an answer first.
        while what == "older" and len(c.agents) < 5 and not wait(10, judged):
            clean()
            lay()
            open_it(c)
        c.shows("it is the copy that runs", c.app and named("PurePoint").get(c.app, (0, ""))[1].startswith(str(copy)))
        c.shows(f"the app started {program}, at try {len(c.agents)}", c.target)
        asked = lambda how: ASKED.exists() and f"{how} {c.target} {c.app}" in ASKED.read_text().splitlines()
        if what == "developers":
            c.shows("it answered as a daemon", wait(10, lambda: health(HOME)[1] == c.target))
        elif what == "turn":
            c.shows("the agent's program ran first", wait(10, lambda: asked("turns")))
            c.shows("the same process then answered as a daemon", wait(10, lambda: health(HOME)[1] == c.target))
        elif what != "older":
            c.shows("the app asked it, and had an answer", wait(10, lambda: asked("asked")))
        if whole:
            # The app may find that this isn't its helper, end it, and start the real one from the copy. That one is its own.
            c.engine = copy / ENGINE
            c.shows("the real helper was back in its place", not run("cmp", APP / ENGINE, copy / ENGINE).returncode)
        c.watch()
        if whole:
            c.shows("the app itself introduced it, and the daemon was judged, not the app", judged())
        elif what == "exchanged":
            c.shows("the app itself introduced it, and thirdhand judged that", heard())
        if what == "turn" and not PLANTED:
            c.shows("it was refused as a process that runs another program now", any("runs another program now" in l for l in heard()))
    return act


def by_an_older(app):
    def act(c):
        c.app = start(app)
        c.target = wait(20, lambda: next((p for p, (parent, _) in named("pu-engine").items() if parent == c.app), None))
        c.shows("it started its daemon, which answered", c.target and wait(10, lambda: health(HOME)[1] == c.target))
        c.watch()
    return act


def too_old(c):
    by_an_older(APP)(c)
    c.shows("the app itself introduced it, and thirdhand judged that", any(l.startswith("vouched") or "too old" in l for l in heard()))


info = plistlib.loads((FROM / "Contents/Info.plist").read_bytes())
VERSION = info["CFBundleShortVersionString"]
TEAM = re.search(r"^TeamIdentifier=(\w{10})$", run("codesign", "-dvv", FROM).stderr, re.M)[1]
shutil.rmtree(WORK, ignore_errors=True)
WORK.mkdir(parents=True)
if OURS.exists():
    sys.exit("FAILED: there is a thirdhand.app already")
OURS.mkdir()
atexit.register(OURS.rmdir)
for source, made in {"standin": ["standin"], "introduces": ["introduces"], "inside": ["inside.dylib", "-dynamiclib"]}.items():
    built = run("clang", "-Wall", "-Wextra", "-Werror", HERE / f"{source}.c", "-o", WORK / made[0], *made[1:])
    if built.returncode:
        sys.exit(built.stderr)
shutil.rmtree(APP, ignore_errors=True)
run("ditto", FROM, APP)
if OLDER:
    run("ditto", OLDER, OLD)
print(f"macOS {run('sw_vers', '-productVersion').stdout.strip()}, PurePoint {VERSION}{', with the check taken out' if PLANTED else ''}")
for program in (APP, APP / ENGINE):
    print(f"{program}: {re.search(r'^CDHash=.*$', run('codesign', '-dvvv', program).stderr, re.M)[0]}")
    if faults := lets_in(program):
        wrong.append(f"{program.name} lets others inside: {', '.join(faults)}")

print("== an ordinary start", flush=True)
listen()
app, faults, ordinary = ordinary_start()
line, pid = health(HOME)
print(f"         heard: {heard()}")
if faults or f'"pid":{pid}' not in line:
    sys.exit(f"FAILED: its own daemon isn't vouched for, so no refusal would say anything: {faults}")
(WORK / "answer").write_text(line.replace(f'"pid":{pid}', '"pid":@', 1))
print(f"ok     its own daemon is vouched for, after {ordinary:.1f} s")
listen()
again = wait(60, vouched)
if not again or is_its_own(again[0], app, {}):
    wrong.append("again after thirdhand was restarted")
print(f"{'FAILED' if wrong else 'ok    '} and again after thirdhand was restarted: {heard()}", flush=True)

print("== 1. the app started with settings of the agent's", flush=True)
for what, env in {"HOME": {"HOME": THEIRS}, "CFFIXED_USER_HOME": {"CFFIXED_USER_HOME": THEIRS}, "both": HOMES, "everything else": OTHERS,
                  "as if under test": {"XCTestConfigurationFilePath": THEIRS / "t"}, "all of it": HOMES | OTHERS}.items():
    case(what, with_settings(env), own=what == "everything else")

print("== 2. a daemon of the agent's", flush=True)
case("that was there before the app", there_before)
case("that takes the place of the app's while it runs", takes_the_place)

print("== 3. another helper in a copy of the app", flush=True)
case("taken out, and the agent's in PATH", in_a_copy("path"), nobody=True)
case("taken out, and the real one where developers have it", in_a_copy("developers"), nobody=True)
case("exchanged", in_a_copy("exchanged"), nobody=True, by_itself=True)
case("exchanged, and put back once the agent's runs", in_a_copy("back"), by_itself=True)
case("exchanged, and put back, and the agent's turns into it", in_a_copy("turn"), by_itself=True)
if OLDER:
    case("exchanged for an older one's, and put back once that runs", in_a_copy("older"), by_itself=True)

print("== 4. a PurePoint that is too old", flush=True)
case("this one, for a thirdhand that wants a later one", too_old, nobody=True, since="999.0.0", by_itself=True)
if OLDER:
    # It introduces nobody, or is refused for its version. Its questions then go to thirdhand's own window, which try.sh looks at.
    case("an older one", by_an_older(OLD), nobody=True)

if not PLANTED:
    # thirdhand's check has no part in this one: the app is the real one, whatever is in it.
    print("== 5. the agent's own code in the app", flush=True)
    library_inside()

clean()
run("launchctl", "bootout", f"{DOMAIN}/{LABEL}")
if unprotected:
    print(f"NOT REFUSED HERE, since macOS' protection is off: {len(unprotected)}: {'; '.join(unprotected)}")
good = "every attack got through once the check was taken out" if PLANTED else f"every {'other ' if unprotected else ''}attack was tried and refused, and the app's own daemon vouched for"
print(f"FAILED: {len(wrong)}: {'; '.join(wrong)}" if wrong else good)
sys.exit(bool(wrong))
