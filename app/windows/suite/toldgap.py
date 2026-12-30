"""Measures "typing without a pause" of beside.py again and again: toldgap.py ARM [ROUNDS]"""
import os, pathlib, re, sys
os.environ["THIRDHAND_TRACE"] = "1"; arm, rounds = sys.argv[1], int(sys.argv[2]); at = pathlib.Path(__file__).parent
source = (at / "beside.py").read_text("utf8"); exec(compile(source[:source.index('check("typing with pauses"')], "beside.py", "exec"))
told = other = lost = 0; loans = []
def held(trace):
    """How long each loan lasted, in ms: from the first word that it begins to the next that it is over."""
    since = None
    for l in trace.splitlines():
        if m := re.match(r"([\d.]+) HOLD (begins|over)", l):
            if m[2] == "begins": since = since or float(m[1])
            elif since: yield (float(m[1]) - since) * 1000; since = None
def place(trace):
    """Where in its loan the key lies that was told: ms after the beginning, ms before the end."""
    for l in trace.splitlines():
        if m := re.search(r"TOLD (\d+) key at (\d+), now (\d+), holds \[(.*)\]", l):
            for pid, a, b in re.findall(r"\((\d+), (\d+), (None|Some\(\d+\))\)", m[4]):
                if pid == m[1]: yield f"{int(m[2]) - int(a)} ms after the beginning, " + ("the end not known yet" if b == "None" else f"{int(b[5:-1]) - int(m[2])} ms before the end") + f", told {int(m[3]) - int(m[2])} ms after the key"
for n in range(rounds):
    size = here.TRACE.stat().st_size if here.TRACE.exists() else 0
    ok, said, ms, out = beside((.06, .06, 0, 2.2), form); lost += said["typed"] != said["arrived"]; key = "A key of the person's" in out
    told += key; other += not ok and not key
    with open(here.TRACE, "rb") as f: f.seek(size); trace = f.read().decode("utf8", "replace")
    long = list(held(trace)); loans += long
    if not ok or key:
        print("PLACE " + arm + ": " + "; ".join(place(trace)) + "; loans of this round, ms: " + ", ".join(f"{x:.1f}" for x in long), flush=True)
        print(f"ROUND {n} {arm}: told {key}, keys arrived {said['typed'] == said['arrived']}, front {said['front']}, came {said['came']}, away {said['away']}\n   {out[:260]!r}\n" + "\n".join("   " + l[:260] for l in trace.splitlines() if re.search("TOLD|HOLD|the front", l))[-1800:], flush=True)
loans.sort(); print(f"LOANS {arm}: {len(loans)} in {rounds} rounds, ms: " + " ".join(f"{x:.1f}" for x in loans), flush=True)
print(f"ARM {arm}: {rounds} rounds, a key told {told}, keys lost {lost}, wrong otherwise {other}", flush=True); mcp.stop(); here.close(APP)
