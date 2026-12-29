"""Whether a program hears of another's window before it hears its own event that came after it. thirdhand builds on that: see `caught_up`.
The other program hides and shows a window, says so, and only then we send our event. Two hooks on one thread, as thirdhand has them; every processor busy."""
import ctypes, multiprocessing, os, subprocess, sys, time
from ctypes import wintypes as t
u, H = ctypes.windll.user32, ctypes.c_void_p; WORD, SHOW, HIDE = 0x1D3, 0x8002, 0x8003
def burn():
    while True: pass
if __name__ == "__main__" and "other" in sys.argv:
    u.CreateWindowExW.restype = H; w = u.CreateWindowExW(0x08000080, "Static", "order", 0x90000000, 5, 5, 40, 40, None, None, None, None); m = t.MSG(); print(w, flush=True)
    while sys.stdin.readline():
        u.ShowWindow(H(w), 0); u.ShowWindow(H(w), 4)
        while u.PeekMessageW(ctypes.byref(m), None, 0, 0, 1): u.DispatchMessageW(ctypes.byref(m))
        print("done", flush=True)
elif __name__ == "__main__":
    if "CI" not in os.environ: sys.exit("this shows a window. Run it in CI")
    PROC = ctypes.WINFUNCTYPE(None, H, t.DWORD, H, t.LONG, t.LONG, t.DWORD, t.DWORD); u.SetWinEventHook.argtypes = [t.DWORD, t.DWORD, H, PROC, t.DWORD, t.DWORD, t.DWORD]; u.SetWinEventHook.restype = H; u.GetDesktopWindow.restype = H; u.NotifyWinEvent.argtypes = [t.DWORD, H, t.LONG, t.LONG]
    p = subprocess.Popen([sys.executable, __file__, "other"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); window = int(p.stdout.readline()); seen, word = [], [0]
    @PROC
    def heard(_, event, w, obj, child, *more):
        if event == WORD and obj == os.getpid(): word[0] = child
        elif w == window and obj == 0 and event in (SHOW, HIDE): seen.append(event)
    hooks = [u.SetWinEventHook(0x8000, 0x80FF, None, heard, p.pid, 0, 2), u.SetWinEventHook(WORD, WORD, None, heard, 0, 0, 0)]; assert all(hooks)
    busy = [multiprocessing.Process(target=burn, daemon=True) for _ in range(os.cpu_count())]; [b.start() for b in busy]; m = t.MSG(); early = lost = 0; waits = []; end = time.time() + 60; n = 0
    while n < 3000 and time.time() < end:
        n += 1; seen.clear(); p.stdin.write("go\n"); p.stdin.flush(); p.stdout.readline(); at = time.perf_counter(); u.NotifyWinEvent(WORD, u.GetDesktopWindow(), os.getpid(), n)
        while word[0] != n and time.perf_counter() - at < 2:
            while word[0] != n and u.PeekMessageW(ctypes.byref(m), None, 0, 0, 1): u.DispatchMessageW(ctypes.byref(m))
        waits.append(time.perf_counter() - at); lost += word[0] != n; early += word[0] == n and seen != [HIDE, SHOW]
    [b.kill() for b in busy]; p.kill(); waits.sort(); print(f"ORDER: {n} rounds, our own event came before the other's {early} times, and not within 2 s {lost} times; it took {waits[len(waits) // 2] * 1000:.1f} ms (longest {waits[-1] * 1000:.0f})", flush=True); sys.exit(bool(early or lost or n < 500))
