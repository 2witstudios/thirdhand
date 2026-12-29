"""Behind the lock no step is done, by the app's own word. It really locks the machine, and nothing unlocks it again, so it is the last of a job."""
import ctypes, json, sys, time, winreg
import here
from here import APP, OUT
import mcp
from mcp import start
if not here.CI: raise SystemExit("this locks the computer. Run it in CI")
STATE = OUT / "locked-state.json"; u = ctypes.windll.user32; u.OpenInputDesktop.restype = ctypes.c_void_p; bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1200]}"), flush=True); ok or bad.append(name)
def locked():
    """Windows lets nobody open the desktop of its lock."""
    d = u.OpenInputDesktop(0, False, 1); d and u.CloseDesktop(ctypes.c_void_p(d)); return not d
def until(is_so, seconds=15):
    end = time.time() + seconds
    while not is_so() and time.time() < end: time.sleep(.05)
    return is_so()
def state(): return json.loads(STATE.read_text("utf-8")) if STATE.exists() else {}
def form(): here.close(APP); STATE.unlink(missing_ok=True); here.app_up(APP, "form", STATE); return until(lambda: STATE.exists() and "button" in c.look(APP)[1])
STEPS = [("type", "Full name", "Behind"), ("choose", "Plan", "Enterprise"), ("click", "Newsletter"), ("click", "Continue")]
# Some hosted machines sign in again by themselves.
with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", 0, winreg.KEY_SET_VALUE) as key: [winreg.SetValueEx(key, name, 0, winreg.REG_SZ, "0") for name in ("AutoAdminLogon", "ForceAutoLogon")]
c = start(full=True); check("the form is there", form()); fresh = state(); said = [c.act(APP, s) for s in STEPS]
check("unlocked, the app hears of these steps", until(lambda: state().get("plan") == "Enterprise"), (state(), said))
check("the form is there again", form() and state() == fresh, state()); u.LockWorkStation(); check("it is locked", until(locked)); time.sleep(1)
said = [c.act(APP, s) for s in STEPS]; time.sleep(1)
check("locked, the app hears of none of them", state() == fresh, (state(), said)); check("the agent hears why", all(not ok and "The computer is locked." in out for ok, out, _ in said), said); check("it was locked all the while", locked())
here.close(APP); mcp.stop(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
