"""Whether asking Windows to keep the display on stops the lock that comes from idling. It is asked first, and the lock mustn't come. Then
it is let go, and the lock has to come: else this shows nothing.

  idle_lock.py saver          a screen saver that wants the password, as the person sets it
  idle_lock.py saver-policy   the same by policy
  idle_lock.py inactivity     the policy "Machine inactivity limit"
  idle_lock.py display        the display's own time, and an administrator who overrides such requests
"""
import ctypes, subprocess, sys, time, winreg as w
import session
KIND = sys.argv[1]; AFTER, WAIT = (60, 130) if KIND == "display" else (20, 60)
u, k = ctypes.windll.user32, ctypes.windll.kernel32
def put(root, path, **values):
    with w.CreateKeyEx(root, path) as key:
        for name, v in values.items(): w.SetValueEx(key, name.replace("_", "."), 0, w.REG_DWORD if isinstance(v, int) else w.REG_SZ, v)
def run(*a): r = subprocess.run(a, capture_output=True, text=True, errors="replace"); print(f"RUN {' '.join(a)}: {r.returncode} {(r.stdout + r.stderr).strip()[:300]}", flush=True)
def told(): u.SendMessageTimeoutW(0xFFFF, 0x1A, 0, ctypes.c_wchar_p("Policy"), 2, 3000, None)
def by_policy():
    """As the security settings write it, so that Windows hears of it."""
    import pathlib, os; f = pathlib.Path(os.environ["RUNNER_TEMP"], "limit.inf")
    f.write_text('[Unicode]\nUnicode=yes\n[Version]\nsignature="$CHICAGO$"\nRevision=1\n[Registry Values]\nMACHINE\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System\\InactivityTimeoutSecs=4,' + str(AFTER) + "\n", "utf-16")
    run("secedit", "/configure", "/db", str(f.with_suffix(".sdb")), "/cfg", str(f), "/areas", "SECURITYPOLICY"); told()
SAVER = {"SCRNSAVE_EXE": r"C:\Windows\System32\scrnsave.scr", "ScreenSaveActive": "1", "ScreenSaverIsSecure": "1", "ScreenSaveTimeOut": str(AFTER)}
if KIND.startswith("saver"):
    put(w.HKEY_CURRENT_USER, r"Software\Policies\Microsoft\Windows\Control Panel\Desktop" if "policy" in KIND else r"Control Panel\Desktop", **SAVER)
    if "policy" not in KIND: print("SET", [u.SystemParametersInfoW(a, v, None, 2) for a, v in ((0x11, 1), (0x0F, AFTER), (0x77, 1))], flush=True)
    else: run("rundll32.exe", "user32.dll,UpdatePerUserSystemParameters", "1,", "True"); told()
elif KIND == "inactivity": put(w.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", InactivityTimeoutSecs=AFTER); by_policy()
else: run("powercfg", "/change", "monitor-timeout-ac", "1"); run("powercfg", "/requests")
running, secure, timeout = ctypes.c_int(), ctypes.c_int(), ctypes.c_int()
for action, into in ((0x10, running), (0x76, secure), (0x0E, timeout)): u.SystemParametersInfoW(action, 0, ctypes.byref(into), 0)
print(f"SETTINGS screen saver on {running.value}, asks for the password {secure.value}, after {timeout.value} s; {session.state()}", flush=True)
def waits(name, over):
    """Nobody touches it. Says when the saver ran, the display went off and the session locked."""
    u.mouse_event(1, 1, 0, 0, 0); time.sleep(.5); u.mouse_event(1, -1, 0, 0, 0); began = time.time(); seen, most, saver = {}, 0, ctypes.c_int()
    while time.time() - began < WAIT:
        u.SystemParametersInfoW(0x72, 0, ctypes.byref(saver), 0); most = max(most, session.idle())
        for what, so in (("the saver ran", saver.value), ("the display went off", session.SCREEN["now"] == "off"), ("LOCKED", session.flags() == 0)):
            if so and what not in seen: seen[what] = round(time.time() - began, 1)
        if "LOCKED" in seen: break
        time.sleep(.25)
    if "the saver ran" in seen and "LOCKED" not in seen: u.mouse_event(1, 40, 0, 0, 0); so = session.until(lambda: session.flags() == 0, 8); print(f"TOUCHED while the saver ran: locked then: {so}; {session.state()}", flush=True)
    print(f"IDLE {KIND} | {name} | {seen or 'nothing happened'} (seconds) | longest without a touch {most:.0f} s of {time.time() - began:.0f} | {session.state()}", flush=True); return seen
print("SIGNS IN BY ITSELF", session.signs_in_by_itself(off=True), flush=True)
was = k.SetThreadExecutionState(ctypes.c_uint(0x80000003).value); print(f"ASKED to keep the display on, answer {was:#x}", flush=True)
kept = waits("asked to keep the display on", None)
if KIND == "display" and "LOCKED" not in kept: run("powercfg", "/requests"); run("powercfg", "/requestsoverride", "PROCESS", "python.exe", "DISPLAY"); run("powercfg", "/requestsoverride"); waits("asked, and an administrator overrides it", None); session.screen_on()
k.SetThreadExecutionState(ctypes.c_uint(0x80000000).value)
if "LOCKED" not in kept: waits("let go", None)
print("END", session.state(), flush=True)
