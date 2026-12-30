"""One line for a turn, and one for each key that went to theirs: sum.py N ARM < what the test said"""
import re, sys
n, arm = sys.argv[1:3]; gap = came = heard = None; late = []; gaps, wrong, tries, ours, held, told = [], [], 0, 0, 0, 0
for l in sys.stdin.read().splitlines():
    if m := re.search(r"GAP (\d+) (\d+) (\w+)", l): gap = [int(m[1]), int(m[2]), m[3]]
    elif "GAP held back" in l: gap = None
    elif m := re.search(r"CAME (\d+) (\d+)", l): came = [int(m[1]), int(m[2])]
    if (m := re.search(r"HEARD (\d+)", l)) and heard is None: heard = int(m[1])
    if m := re.search(r"TRY (\d+) theirs (\w+) ours (\w+) told (\w+)", l):
        tries += 1; ours += m[3] == "true"
        if gap and heard: late.append((heard - gap[1]) / 10)
        if gap: gaps.append((gap[1] - gap[0]) / 10)
        else: held += 1
        if m[2] == "true":
            told += m[4] == "true"; wrong.append(f"  KEY {n} {arm} try {m[1]}: told {m[4]}; look to sent " + (f"{(gap[1]-gap[0])/10:.1f} us; astray seen {gap[2]}; their window asked for the front {(came[0]-gap[1])/10:.0f} us after the key was sent, and was done {(came[1]-gap[1])/10:.0f} us after; the key was heard " + (f"{(heard-gap[1])/10:.0f} us after" if heard else "never") if gap and came else "not known"))
        gap = came = heard = None
gaps.sort(); late.sort(); print(f"TURN {n} {arm}: {tries} tries, {ours} ours, {len(wrong)} theirs, {told} of those told, {len(wrong) - told} UNTOLD, {held} held back; look to sent, us: middle {gaps[len(gaps)//2] if gaps else '-'}, most {gaps[-1] if gaps else '-'}; sent to heard, us: middle {late[len(late)//2] if late else '-'}, most {late[-1] if late else '-'}")
print("\n".join(wrong), end="\n" if wrong else "")
