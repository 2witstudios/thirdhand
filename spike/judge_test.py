"""The judge against made-up data whose answer is known. Opens nothing."""
import random
import judge
r = random.Random(5); ms = lambda c, sd=.08: int(max(.2, r.gauss(c, c * sd)) * 1e6); same = lambda got, want: (got == want) or exit(f"wanted {want}, got {got}")
base = [ms(300) for _ in range(150)]
say = lambda f, q=.5, n=150: judge.verdict(*judge.ratio([int(b * f * r.gauss(1, .03)) for b in base[:n]], base[:n], q)[1:])
for f, want in ((.8, "within 10%"), (1.0, "within 10%"), (1.04, "within 10%"), (1.2, "more than 10% slower"), (1.1, "open")): same(say(f), want)
same(say(1.0, .95), "within 10%"); same(say(1.4, .95), "more than 10% slower"); assert "too few" in judge.speed("x", {"swift": base[:3], "rust": base[:9]})
# Uneven ends: a round only one side finished isn't counted.
assert "(9 rounds)" in judge.speed("x", {"swift": base[:9], "rust": base[:10]})
def walk(leak, wobble=20_000): return [[n, 9_000_000 + leak * n + r.choice([0, 16384]), 3_000_000 + leak * n + r.randrange(wobble), 50_000_000, 3e8] for n in range(0, 600, 10)]
grows = lambda leak: judge.growth(*judge.line([(x[0], x[2]) for x in walk(leak)[6:]])[1:])
same(grows(0), "doesn't grow"); same(grows(400), "grows"); same(grows(3000), "grows"); same(grows(105), "open")
assert "doesn't grow" in judge.memory({"rust": {"rows": walk(0)}}) and "too few" in judge.memory({"rust": {"rows": walk(0)[:5]}})
at = lambda i: 1_000_000_000_000 + i * 250_000_000
d = {"changes": [["text", at(i)] if i % 2 else ["quiet", at(i)] for i in range(20)], "events": {"Rust": [[str(at(i) + 4_000_000), "AXValueChanged", "AXStaticText", ""] for i in range(1, 20, 2)] + [["5", "AXCreated", "", ""]]}}
t = judge.events("x", d); assert "| text | 10/10, 4.0, 4.0: ValueChanged statictext |" in t and "| quiet | 0/10: **none** |" in t, t
run = [[3e6, 9e7, 1e6, 2.6e8, 10, at(i)] for i in range(8)]
t = judge.act({"runs": {"swift": run, "rust": run}, "menu events": [[str(at(i) - 5_000_000), "AXMenuClosed", "AXMenu", ""] for i in range(8)]}); assert "8 of 8 times, median 260.0 ms" in t and "came -5.0 ms" in t, t
assert "Cold" not in judge.reads({"warm": {"swift": base, "rust": base}, "cold": {"swift": [], "rust": []}})
assert "2.0%" in judge.calls({"rust": {"reads": 5, "total": 1000, "calls": {"CopyAttributeValue": [5, 980]}}})
print("the judge is right on made-up data")
