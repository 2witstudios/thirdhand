"""The Proof lane's checks on its own test apps in the other toolkits, with this program. `PROOF` is a checkout of theirs
with the apps built. Their list of quirks isn't used: here each of them is a failure.
usage: toolkits.py win32|winforms|wpf|winui|electron|web ..."""
import os, pathlib, sys
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
full = True
begin = mcp.start; mcp.start = lambda refuse_all=True: begin(full=full)
import check
check.QUIRKS = []; check.start = mcp.start

def deleting_is_asked_about(app, _):
    """The one check that needs a caller who is asked."""
    global full
    full = False
    try: return check.deleting_is_asked_about(app, check.Agent())
    finally: full = True
def main(names):
    check.CHECKS = [c for c in check.CHECKS if c is not check.deleting_is_asked_about]; bad = check.main(names)
    check.CHECKS = [deleting_is_asked_about]; bad = check.main(names) or bad
    mcp.stop(); mcp.not_confirmed(); return bad
sys.exit(main(sys.argv[1:]))
