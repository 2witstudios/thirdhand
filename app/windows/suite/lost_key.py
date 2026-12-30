"""A trial: is a key of the person's lost, or only late, some 2 s after an app was sent back? main and the head to come in turns, in one job, so that both
have the same machine. Each block is a program of its own with five rounds, as `unreported.rs` has them. "ever": as it is for everybody. "deaf": nothing is
reported to us from the first round on. "alone": thirdhand does nothing and no app comes, so what is lost there is the machine's.
usage: lost_key.py MAINFOLDER HEADFOLDER [CYCLES] [MINUTES]"""
import collections, json, math, os, pathlib, statistics, subprocess, sys, time
def built(folder):
    """The test program of that checkout."""
    out = subprocess.run(["cargo", "test", "-p", "windows-hands", "--locked", "--test", "lost_key", "--no-run", "--message-format", "json"], cwd=folder, stdout=subprocess.PIPE, text=True, check=True).stdout
    return next(m["executable"] for m in map(json.loads, (l for l in out.splitlines() if l.startswith("{"))) if m.get("executable") and m["target"]["name"] == "lost_key")
def block(program, how):
    """What one block printed. One that hangs is ended with its apps, which are named as nothing else on a hosted machine is."""
    p = subprocess.Popen([program, "--ignored", "--exact", "--nocapture", "a_key_after_an_app_was_sent_back"], env={**os.environ, "HOW": how}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf8", errors="replace")
    try: return p.communicate(timeout=120)[0]
    except subprocess.TimeoutExpired: subprocess.run(["taskkill", "/f", "/t", "/pid", str(p.pid)], capture_output=True); return p.communicate()[0] + "\nit hung"
def rounds(text):
    """(round, kind, ms until it was written down, ms the app was in front, whether it came, keys that went into the agent's app, trail)"""
    rows = [l.split("ROUND|", 1)[1].split("|", 7) for l in text.splitlines() if "ROUND|" in l]
    return [(int(n), kind, None if after == "-" else int(after), int(there), came == "true", int(went), trail) for _, n, kind, after, there, came, went, trail in rows]
def worse(a, n, b, m):
    """How likely the second has b or more of all the lost ones by chance alone, if both are alike (Fisher, one side)."""
    return sum(math.comb(m, k) * math.comb(n, a + b - k) for k in range(b, min(m, a + b) + 1) if a + b - k <= n) / math.comb(n + m, a + b)
def told(all, broken, want):
    """The table, and what is wrong."""
    wrong = []; count = lambda key, kind: sum(r[1] == kind for r in all[key])
    alone = ("nobody", "alone"); machine, of = count(alone, "LOST"), len(all[alone])
    if machine:
        print(f"FIRST OF ALL: the machine loses keys by itself, {machine} of {of} with thirdhand doing nothing and no app coming. What is lost in the other kinds counts only as far as it is more than that:")
        for key in sorted(all):
            if key != alone and all[key]: print(f"  {' '.join(key)}: {count(key, 'LOST')} of {len(all[key])}; by the machine alone it would be at least as many in {worse(machine, of, count(key, 'LOST'), len(all[key])):.0%} of such trials")
    for (who, how), rows in sorted(all.items()):
        lost, late, times = count((who, how), "LOST"), [r[2] for r in rows if r[1] == "LATE"], [r[2] for r in rows if r[1] == "in time"]
        print(f"{who} {how}: {len(rows)} rounds, {lost} LOST (rounds {[r[0] for r in rows if r[1] == 'LOST']}), {len(late)} late (ms {sorted(late)}, rounds {[r[0] for r in rows if r[1] == 'LATE']}); in time: half within {statistics.median(times) if times else '-'} ms, all within {max(times, default='-')}; "
            f"into the agent's app: {sum(r[5] for r in rows)}; the app didn't come in {sum(not r[4] for r in rows) if how != 'alone' else '-'}, stayed over 150 ms in {sum(r[3] > 150 for r in rows)}; blocks that broke: {broken[who, how]}", flush=True)
        if lost: wrong.append(f"{who} {how}: {lost} lost")
        if len(rows) < want: wrong.append(f"{who} {how}: only {len(rows)} rounds of {want}")
    for how in ("ever", "deaf"):
        a, b = ("main", how), ("head", how)
        if all[a] and all[b]: print(f"{how}: lost {count(a, 'LOST')} of {len(all[a])} on main and {count(b, 'LOST')} of {len(all[b])} on the head; if both were alike, the head would be at least as bad in {worse(count(a, 'LOST'), len(all[a]), count(b, 'LOST'), len(all[b])):.0%} of such trials")
    print("WRONG:" if wrong else "nothing wrong", wrong or ""); return wrong
def main():
    if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
    folders, cycles, end = sys.argv[1:3], int(sys.argv[3]) if len(sys.argv) > 3 else 60, time.time() + 60 * int(sys.argv[4]) if len(sys.argv) > 4 else math.inf
    programs = dict(zip(("main", "head"), map(built, folders))); programs["nobody"] = programs["main"]
    # First of all that each kind is told as what it is. A trial that can't tell them apart is worth nothing.
    for how, kind in (("forgets", "LOST"), ("dawdles", "LATE")):
        text = block(programs["main"], how); got = [(r[1], r[2]) for r in rounds(text)]; print("planted", how, got, flush=True)
        if [k for k, _ in got] != [kind] * 5 or kind == "LATE" and any(ms < 1000 for _, ms in got): print(text[-3000:]); sys.exit("THE TRIAL CAN'T TELL LOST FROM LATE: nothing else is tried")
    all, broken = collections.defaultdict(list), collections.Counter(); order = [("main", "deaf"), ("head", "deaf"), ("nobody", "alone"), ("head", "ever"), ("main", "ever")]
    for key in order: all[key]
    for n in range(cycles):
        if time.time() > end: print(f"the time is up after {n} cycles"); break
        for who, how in order if n % 2 == 0 else order[::-1]:
            text = block(programs[who], how); rows = rounds(text); all[who, how] += rows
            if "BLOCK ENDED" not in text: broken[who, how] += 1; print(f"cycle {n}, {who} {how}: it broke after {len(rows)} rounds: {text[-1500:]}", flush=True)
            for r in rows:
                if r[1] != "in time": print(f"cycle {n}, {who} {how}, round {r[0]}: {r[1]}, after {r[2]} ms; the app was there {r[3]} ms; into the agent's app: {r[5]}; {r[6]}", flush=True)
        if sum(broken.values()) > 20: print("too many blocks break"); break
        if n % 10 == 9: print(f"{n + 1} cycles", {f"{w} {h}": len(r) for (w, h), r in all.items()}, flush=True)
    sys.exit(bool(told(all, broken, 5 * cycles)))
if __name__ == "__main__": main()
