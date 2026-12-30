"""One line for a turn, one for each key that went to theirs: sums.py N ARM < what the test said"""
import re, sys
n, arm = sys.argv[1:3]; sent = came = None; gaps, wrong, tries, ours, told = [], [], 0, 0, 0
for l in sys.stdin.read().splitlines():
    if m := re.search(r"SENT (\d+) (\d+)", l): sent = [int(m[1]), int(m[2])]
    if m := re.search(r"CAME (\d+) (\d+)", l): came = [int(m[1]), int(m[2])]
    if m := re.search(r"TRY (\d+) theirs (\w+) ours (\w+) told (\w+)", l):
        tries += 1; ours += m[3] == "true"
        if sent: gaps.append((sent[1] - sent[0]) / 10)
        if m[2] == "true": told += m[4] == "true"; wrong.append(f"  KEY {n} {arm} try {m[1]}: told {m[4]}" + (f"; the app's last answer {(sent[1]-sent[0])/10:.0f} us before the key; their window asked {(sent[1]-came[0])/10:.0f} us before it, and was there {(came[1]-sent[1])/10:.0f} us after" if sent and came else ""))
        sent = came = None
gaps.sort(); print(f"TURN {n} {arm}: {tries} tries, {ours} ours, {len(wrong)} theirs, {told} of those told, {len(wrong) - told} UNTOLD; the app's last answer to the key, us: middle {gaps[len(gaps)//2] if gaps else '-'}, most {gaps[-1] if gaps else '-'}")
print("\n".join(wrong), end="\n" if wrong else "")
