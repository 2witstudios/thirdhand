"""Measures "typing without a pause" of beside.py again and again: toldgap.py ARM [ROUNDS]"""
import os, pathlib, re, sys
os.environ["THIRDHAND_TRACE"] = "1"; arm, rounds = sys.argv[1], int(sys.argv[2]); at = pathlib.Path(__file__).parent
source = (at / "beside.py").read_text("utf8"); exec(compile(source[:source.index('check("typing with pauses"')], "beside.py", "exec"))
told = other = lost = 0
for n in range(rounds):
    size = here.TRACE.stat().st_size if here.TRACE.exists() else 0
    ok, said, ms, out = beside((.06, .06, 0, 2.2), form); lost += said["typed"] != said["arrived"]; key = "A key of the person's" in out
    told += key; other += not ok and not key
    if not ok or key:
        with open(here.TRACE, "rb") as f: f.seek(size); trace = f.read().decode("utf8", "replace")
        print(f"ROUND {n} {arm}: told {key}, keys arrived {said['typed'] == said['arrived']}, front {said['front']}, came {said['came']}, away {said['away']}\n   {out[:260]!r}\n" + "\n".join("   " + l[:260] for l in trace.splitlines() if re.search("TOLD|HOLD|the front", l))[-1800:], flush=True)
print(f"ARM {arm}: {rounds} rounds, a key told {told}, keys lost {lost}, wrong otherwise {other}", flush=True); mcp.stop(); here.close(APP)
