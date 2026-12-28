"""How late macOS ends a short wait here, and in a program that this one starts: waits.py. What was started wrongly is up to 0.1 s late."""
import subprocess, sys, time

def late(seconds=.02, times=40):
    """The middle and the most, in ms over what was asked."""
    took = []
    for _ in range(times): t = time.perf_counter(); time.sleep(seconds); took.append((time.perf_counter() - t - seconds) * 1000)
    return f"{sorted(took)[times // 2]:.1f} ms late in the middle, {max(took):.1f} at most"

if __name__ == "__main__":
    print(f"{sys.argv[1] if sys.argv[1:] else 'a wait of 20 ms here'}: {late()}", flush=True)
    if not sys.argv[1:]: subprocess.run([sys.executable, __file__, "and in a program started from here"], check=True)
