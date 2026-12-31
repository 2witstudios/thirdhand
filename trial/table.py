"""table.py <folder>: what each version's rounds came to, from <n>-<version>.log."""
import collections, pathlib, re, statistics, sys
every = collections.defaultdict(list)
for log in sorted(pathlib.Path(sys.argv[1]).glob("*.log"), key=lambda p: int(p.name.split("-")[0])):
    n, version = log.stem.split("-"); got = re.findall(r"^RESULT (Google Chrome|Safari) (.*)$", log.read_text("utf-8", "replace"), re.M)
    for browser, said in got: print(f"{n:>2} {version} {browser}: {said[:160]}"); every[browser, version].append(said)
    if len(got) != 5: print(f"{n:>2} {version}: ONLY {len(got)} of 5 results")
print()
for (browser, version), said in sorted(every.items()):
    text = "\n".join(said); all = lambda what: re.findall(rf"\b{what}=(\w+)", text); times = [int(t) for t in all("first") if t != "never"]
    print(f"{browser}, {version}: first read, ms {all('first')}, median {statistics.median(times) if times else '-'}, over 20 s {sum(t == 'never' or int(t) > 20000 for t in all('first'))}; "
          f"no answer before it {all('hung')}; later reads: medians {all('median')}, longest {all('longest')}, no answer {all('none')}, in a row {all('row')}; pasted {all('pasted')}")
