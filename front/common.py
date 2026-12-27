"""What the tries share. Only for GitHub's hosted Macs: it takes the front and sends keys."""
import json, os, queue, subprocess, sys, threading, time
from pathlib import Path

if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("this takes the front and sends keys: only on a hosted machine")

OUT = Path("front/out")
BEGAN = time.monotonic()
lines, new = [], threading.Condition()
report = []


class Program:
    def __init__(self, name, *args):
        self.name = name
        self.p = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        threading.Thread(target=self.pump, daemon=True).start()

    def pump(self):
        for line in self.p.stdout:
            at, who, what, about = line.rstrip("\n").split("\t")
            with new:
                lines.append((int(at), who, what, about))
                new.notify_all()

    def do(self, line):
        self.p.stdin.write(line + "\n")
        self.p.stdin.flush()


def wait(who, what, about="", since=0, limit=5.0):
    """The first such line after `since`, or nothing in time."""
    end = time.monotonic() + limit
    with new:
        while True:
            hit = next((l for l in sorted(lines) if l[0] > since and l[1] == who and l[2] == what and about in l[3]), None)
            if hit or time.monotonic() > end:
                return hit
            new.wait(max(0.001, end - time.monotonic()))


def now():
    return time.clock_gettime_ns(time.CLOCK_UPTIME_RAW)


def say(text):
    print(f"[{time.monotonic() - BEGAN:5.1f} s] {text}", flush=True)


def look(host, why):
    since = now()
    host.do(f"look {why}")
    wait("look", why, "windows=", since=since)
    asn = subprocess.run(["lsappinfo", "front"], capture_output=True, text=True, timeout=5).stdout.strip()
    front = subprocess.run(["lsappinfo", "info", "-only", "name", asn], capture_output=True, text=True, timeout=5).stdout.strip()
    got = [l[3] for l in sorted(lines) if l[0] > since and l[1] == "look" and l[2] == why] + [f"lsappinfo={front}"]
    return got


def heard(since, skip=("look",)):
    return [f"+{(l[0] - since) / 1e6:.1f} {l[1]}: {l[2]} {l[3]}".strip() for l in sorted(lines) if l[0] > since and l[1] not in skip]


def tell(row):
    report.append(row)
    say(json.dumps(row))


def finish(name):
    (OUT / f"{name}.tsv").write_text("\n".join("\t".join(map(str, l)) for l in sorted(lines)))
    (OUT / f"{name}.json").write_text(json.dumps(report, indent=1))
    for p in ("host", "One", "Two", "Launcher", "TextEdit"):
        subprocess.run(["pkill", "-KILL", "-x", p])
    say("finished")
