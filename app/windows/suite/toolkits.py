"""The Proof lane's checks on its own test apps in the other toolkits, with this program. `PROOF` is a checkout of theirs
with the apps built. Their list of quirks isn't used: here each of them is a failure.
usage: toolkits.py win32|winforms|wpf|winui|electron|web ..."""
import ctypes, os, pathlib, sys, time
import here, mcp
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps"))
here.WINDOWS, here.close_thirdhand = True, mcp.stop
full = True
begin = mcp.start; mcp.start = lambda refuse_all=True: begin(full=full)
import check
check.QUIRKS = []; check.start = mcp.start
close = check.App.close
def closing(app):
    """How long each app was in front, for those that shouldn't have been."""
    moves = list(app.watch.moves) + [(time.time(), "")]
    stays = [f"{pathlib.PureWindowsPath(a).name} {(moves[i + 1][0] - t) * 1000:.0f} ms" for i, (t, a) in enumerate(moves[:-1]) if t >= app.launched and a != moves[0][1]]
    if stays: print("       in front:", ", ".join(stays))
    close(app)
check.App.close = closing
launch = check.App.__init__
def launching(app, name):
    """An app that was just started may take the front until the person's next key. On a real computer that comes soon."""
    launch(app, name)
    for up in (0, 2): ctypes.windll.user32.keybd_event(0x10, 0, up, None)
check.App.__init__ = launching
menu = check.menu
def menu_or_look(app, agent):
    """Where the menu step fails, what there is instead."""
    ok, out = menu(app, agent); return ok, out if ok else out + "\n" + agent.look(app)[1][:900]
menu_or_look.__name__ = "menu"; check.CHECKS = [menu_or_look if c is menu else c for c in check.CHECKS]

def choosing_at_once(app, agent):
    """A list that is only just being built must not be taken for a short one. A fresh app each time, and seldom wrong."""
    if app.name not in ("wpf", "winui"): return True, ""
    wrong, kept = [], check.OUT; check.OUT = kept / "again"; check.OUT.mkdir(exist_ok=True)  # the app that is open has its log open
    try:
        for n in range(15):
            one, plan = check.App(app.name), ("Team", "Enterprise")[n % 2]
            try:
                ok, out = agent.act(one, ("choose", "Plan", plan))
                if not ok or not one.told("changed", plan): wrong.append(f"try {n}: {out}")
            finally: one.close()
    finally: check.OUT = kept
    return not wrong, f"{len(wrong)} of 15 wrong\n" + "\n".join(wrong[:2])
check.CHECKS.append(choosing_at_once)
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
lock = ctypes.c_uint(); ctypes.windll.user32.SystemParametersInfoW(0x2000, 0, ctypes.byref(lock), 0)
print(f"apps may not come forward for {lock.value / 1000:g} s after a key (200 s on an ordinary computer)")
sys.exit(main(sys.argv[1:]))
