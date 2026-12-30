"""Behind the lock no step is done, by the app's own word, and behind a screen saver without a password none that needs a real key. It really locks the machine, and nothing unlocks it again, so it is the last of a job."""
import ctypes, json, subprocess, sys, time, winreg
import here
from here import APP, OUT
import mcp
from mcp import start
if not here.CI: raise SystemExit("this locks the computer. Run it in CI")
STATE = OUT / "locked-state.json"; u = ctypes.windll.user32; u.OpenInputDesktop.restype = u.FindWindowW.restype = u.GetMenu.restype = ctypes.c_void_p; bad = []
def check(name, ok, saw=""): print(("ok   " if ok else "FAIL ") + name + ("" if ok else f"\n     saw: {str(saw)[:1200]}"), flush=True); ok or bad.append(name)
def locked():
    """Windows lets nobody open the desktop of its lock."""
    d = u.OpenInputDesktop(0, False, 1); d and u.CloseDesktop(ctypes.c_void_p(d)); return not d
def until(is_so, seconds=15):
    end = time.time() + seconds
    while not is_so() and time.time() < end: time.sleep(.05)
    return is_so()
def state(): return json.loads(STATE.read_text("utf-8")) if STATE.exists() else {}
def form(kind="form"): here.close(APP); STATE.unlink(missing_ok=True); here.app_up(APP, kind, STATE); return until(lambda: STATE.exists() and "button" in c.look(APP)[1])
STEPS = [("type", "Full name", "Behind"), ("choose", "Plan", "Enterprise"), ("click", "Newsletter"), ("click", "Continue")]
# Some hosted machines sign in again by themselves.
with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon", 0, winreg.KEY_SET_VALUE) as key: [winreg.SetValueEx(key, name, 0, winreg.REG_SZ, "0") for name in ("AutoAdminLogon", "ForceAutoLogon")]
c = start(full=True); check("the form is there", form()); fresh = state(); said = [c.act(APP, s) for s in STEPS]
check("unlocked, the app hears of these steps", until(lambda: state().get("plan") == "Enterprise"), (state(), said))
# A key that its app hears wherever the cursor is, after a step that goes on from behind: without one in that window no key is sent
# anyway. The app writes it down as "wrong:menu". Its menu must not name the key, or thirdhand uses the menu, which needs no key.
FIRST, KEY, BUTTON = ("type", "Full name", "Behind"), ("press", "ctrl+shift+d"), ("click", "Archive")
SAVE = ("click", "Save")
def saver(): b = ctypes.c_int(); u.SystemParametersInfoW(0x72, 0, ctypes.byref(b), 0); return bool(b.value)
def window(): return ctypes.c_void_p(u.FindWindowW("HandFixture", "Traps"))
def holds(): b = ctypes.create_unicode_buffer(64); u.SendDlgItemMessageW(window(), 10, 0x0D, ctypes.c_size_t(64), b); return b.value
def traps():
    if not form("traps"): return False
    bar = u.GetMenu(window())
    return bool(u.ModifyMenuW(ctypes.c_void_p(bar), 18, 0, ctypes.c_size_t(18), "&Send"))
check("the other window is there, and its menu names no key", traps()); out = c.act(APP, FIRST, KEY)[1]; check("as usual the app hears the key", until(lambda: state()["status"] == "wrong:menu", 3), (state(), out))
with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Control Panel\Desktop", 0, winreg.KEY_SET_VALUE) as key: winreg.SetValueEx(key, "SCRNSAVE.EXE", 0, winreg.REG_SZ, r"C:\Windows\System32\scrnsave.scr")
for what, value in ((0x11, 1), (0x0F, 600), (0x77, 0)): u.SystemParametersInfoW(what, value, None, 2)
check("it is there again, and its menu names no key", traps()); u.PostMessageW(ctypes.c_void_p(u.GetForegroundWindow() or u.GetDesktopWindow()), 0x112, ctypes.c_size_t(0xF140), None); check("a screen saver without a password runs", until(saver)); time.sleep(.5)
ok, out, _ = c.act(APP, BUTTON); check("a press from behind goes on", until(lambda: state()["status"] != "open", 3), (state(), out)); was = state()["status"]
ok, out, _ = c.act(APP, FIRST, KEY); time.sleep(1); check("behind it the app hears the step before, and no key", state()["status"] == was and holds() == "Behind", (state(), holds(), out)); check("the agent hears why", not ok and "2. FAILED" in out and "A screen saver is running" in out, out)
# Nothing is in front then, so the field can't be left, and an app that waits for that would save what stood there before.
ok, out, _ = c.act(APP, SAVE); time.sleep(1); check("after a text Save isn't pressed", not ok and "Nothing was pressed. Text you typed" in out and state()["status"] == was, (state(), out)); check("it ran all the while", saver())
subprocess.run(["taskkill", "/f", "/im", "scrnsave.scr"], capture_output=True); check("it is over", until(lambda: not saver()))
out = c.act(APP, SAVE)[1]; check("then Save is pressed", until(lambda: state()["status"] != was, 3), (state(), out))
check("the form is there again", form() and state() == fresh, state()); u.LockWorkStation(); check("it is locked", until(locked)); time.sleep(1)
said = [c.act(APP, s) for s in STEPS]; time.sleep(1)
check("locked, the app hears of none of them", state() == fresh, (state(), said)); check("the agent hears why", all(not ok and "The computer is locked." in out for ok, out, _ in said), said); check("it was locked all the while", locked())
here.close(APP); mcp.stop(); print(f"{len(bad)} failed"); sys.exit(bool(bad))
