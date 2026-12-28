"""Prints where a program crashed, from macOS's own reports: `crashes.py <program>`."""
import glob, json, os, subprocess, sys, time

program = sys.argv[1]
time.sleep(5)
name = os.path.basename(program)
found = [f for f in sorted(glob.glob(os.path.expanduser("~/Library/Logs/DiagnosticReports/*.ips"))) if os.path.basename(f).startswith(name[:20])]
print(f"RESULT {len(found)} reports of a crash")
for file in found:
    report = json.loads(open(file).read().split("\n", 1)[1])
    images = report["usedImages"]
    print("==", os.path.basename(file), report.get("exception"), report.get("termination"), report.get("asi"))
    for at, thread in enumerate(report["threads"]):
        crashed = thread.get("triggered", False)
        print(("CRASHED " if crashed else "") + f"thread {at} {thread.get('name') or thread.get('queue') or ''}")
        for frame in thread["frames"][: 40 if crashed else 14]:
            image = images[frame["imageIndex"]]
            says = f"{frame.get('symbol', '?')} + {frame.get('symbolLocation', frame['imageOffset'])}"
            if image.get("path", "").endswith(name) or image.get("name") == name:
                address = hex(image["base"] + frame["imageOffset"])
                says = subprocess.run(["atos", "-o", program, "-l", hex(image["base"]), address], capture_output=True, text=True).stdout.strip() or says
            print(f"    {image.get('name', '?')}: {says}")
