"""Whether an app's window answers while something is done to it, by a second pair of eyes: the test's own, not thirdhand's."""
import ctypes, ctypes.wintypes as t, threading, time
u, k = ctypes.WinDLL("user32"), ctypes.WinDLL("kernel32")
u.SendMessageTimeoutW.argtypes = [t.HWND, t.UINT, t.WPARAM, t.LPARAM, t.UINT, t.UINT, ctypes.c_void_p]
k.OpenProcess.restype = t.HANDLE; k.WaitForSingleObject.argtypes = [t.HANDLE, t.DWORD]; k.CloseHandle.argtypes = [t.HANDLE]
def window(pid):
    """Its largest window that shows."""
    found = []
    @ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
    def each(h, _):
        p, r = t.DWORD(), t.RECT(); u.GetWindowThreadProcessId(t.HWND(h), ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(t.HWND(h)): u.GetWindowRect(t.HWND(h), ctypes.byref(r)); found.append(((r.right - r.left) * (r.bottom - r.top), h))
        return True
    u.EnumWindows(each, 0); return max(found, default=(0, None))[1]
def times():
    idle, kernel, user = (ctypes.c_ulonglong() for _ in range(3)); k.GetSystemTimes(*map(ctypes.byref, (idle, kernel, user)))
    return idle.value, kernel.value + user.value  # The kernel's time has the idle time in it.
class Answers:
    """Asks the window every 50 ms for nothing (WM_NULL), and waits at most half a second for that."""
    def __init__(self, pid): self.pid, self.rows, self.on = pid, [], True
    def __enter__(self): self.t = threading.Thread(target=self.go, daemon=True); self.t.start(); return self
    def __exit__(self, *_): self.on = False; self.t.join()
    def go(self):
        h = window(self.pid); process = k.OpenProcess(0x00100000, False, self.pid); before = times()
        while self.on:
            at = time.time(); answered = bool(h) and bool(u.SendMessageTimeoutW(h, 0, 0, 0, 0, 500, ctypes.byref(ctypes.c_size_t()))); took = time.time() - at
            now = times(); idle, all_ = now[0] - before[0], now[1] - before[1]; before = now
            self.rows.append({"at": round(at, 3), "ms": round(took * 1000), "answered": answered, "hung": bool(h) and bool(u.IsHungAppWindow(t.HWND(h))),
                              "alive": bool(process) and k.WaitForSingleObject(process, 0) == 0x102, "busy": round(100 * (1 - idle / all_)) if all_ else None})
            time.sleep(.05)
        if process: k.CloseHandle(process)
    def said(self):
        r = self.rows
        if not r: return {"asked": 0}
        late = [(x["at"], x["ms"]) for x in r if not x["answered"] or x["ms"] > 100]; ok = [x["at"] for x in r if x["answered"]]; busy = [x["busy"] for x in r if x["busy"] is not None]
        return {"asked": len(r), "from": r[0]["at"], "to": r[-1]["at"], "process alive at the end": r[-1]["alive"], "hung": [x["at"] for x in r if x["hung"]][:5],
                "last answer": ok[-1] if ok else None, "answers over 100 ms": late[:8], "slowest ms": max(x["ms"] for x in r), "machine busy %": busy[-20:]}
