"""A browser draws its covered pages for as long as it thinks that Windows shows previews, and thirdhand has it think so. Once thirdhand is gone it has to stop: else it draws
all day for nobody, until something else ends that.

  previews.py chrome|edge ROUNDS    exits 1 if a browser went on after thirdhand had ended by itself, or after one that was killed was followed by another

A killed one can't take its window away: that the browser does go on then is what shows that these rows can tell the two apart."""
from drawing import *

class Test(Page):
    def drawn_by_us(self):
        """Covered, and drawn all the same, as thirdhand has it drawn. Before that it wasn't."""
        mcp.stop(); previews_end()
        if not until(lambda: not drawn(self.h), 8): return False
        self.c = mcp.start(full=True); self.c.look(self.app); return until(lambda: drawn(self.h), 5)
    def row(self, name, many, ends):
        """How often it stopped within 3 s of that, how often it went on, and the longest that it took."""
        got, longest = collections.Counter(), 0
        for _ in range(many):
            if not self.drawn_by_us(): got["doesn't count"] += 1; continue
            began = time.perf_counter(); ends(); stopped = until(lambda: not drawn(self.h), 3); got["stopped" if stopped else "went on"] += 1
            if stopped: longest = max(longest, time.perf_counter() - began)
        print(f"PREVIEWS {name}: {dict(got)}, the longest {longest:.2f} s", flush=True); return got

def killed(): subprocess.run(["taskkill", "/f", "/im", pathlib.Path(mcp.program).name], capture_output=True)
def followed(): killed(); time.sleep(.5); mcp.start(full=True).look("Nobody's app")
if __name__ == "__main__":
    if not here.CI: raise SystemExit("this puts a window over everything. Run it in CI")
    test, many = Test(sys.argv[1], "tiny"), int(sys.argv[2])
    try:
        person = test.covers(); fine = lambda got: got["went on"] == 0 and got["stopped"] >= many * .9
        fine(test.row("thirdhand quits", many, mcp.stop)) or bad("it went on being drawn after thirdhand had quit")
        for ms in (0, 5, 20, 50, 100):
            os.environ["TRIAL_ENDS"] = str(ms); test.row(f"thirdhand quits, its window stays {ms} ms", many, mcp.stop); del os.environ["TRIAL_ENDS"]
        test.row("thirdhand is killed", many, killed)["went on"] >= many * .9 or bad("it stopped after a kill as well, so the other rows show nothing")
        fine(test.row("killed, and another begins", many, followed)) or bad("it went on being drawn with another thirdhand that nobody had look at a page")
        person.kill()
    finally: mcp.stop(); test.w.close()
    print("bad:", BAD, flush=True); sys.exit(bool(BAD))
