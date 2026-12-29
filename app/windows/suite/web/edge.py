"""Measuring: the rows of the window for files, in Edge."""
import pathlib, sys; sys.path[:0] = [str(pathlib.Path(__file__).parent.parent), str(pathlib.Path(__file__).parent)]
import mcp
from mcp import start, stop; from web import Web; from files import asked, files
bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1500]}"), flush=True); ok or bad.append(name)
c = start(full=True); w = Web(browser="Microsoft/Edge/Application/msedge.exe"); a = str(w.pid); them = None
try: them = files(c, w, a, check); them.kill(); asked(start, w, a, check)
finally: w.close(); stop()
print(f"{len(bad)} went wrong: {bad}"); sys.exit(bool(bad))
