"""Whether an app saves the old text, if it takes a field's text only as the focus leaves it, and an agent writes there and presses Save while the person is in
another window of the app.  usage: left.py APP [ROUNDS]"""
import collections, ctypes, json, os, pathlib, random, re, sys, threading, time
import here, mcp
from order import Order, switch_to, t, u
from typist import Person, arrived, click, find_field, into, title
if "CI" not in os.environ: sys.exit("this takes the front, the pointer and the keyboard. Run it in CI")
PROOF = pathlib.Path(os.environ["PROOF"]).resolve(); sys.path.append(str(PROOF / "proof/apps")); os.environ["PROOF_BESIDE"] = "1"
here.WINDOWS, here.close_thirdhand = True, mcp.stop
import check
check.App.how_it_opened = lambda app, shown: ""  # that story needs their own watcher, and isn't read here
NAME, ROUNDS = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 10
c = mcp.start(full=True); app = check.App(NAME); table = collections.defaultdict(collections.Counter); shown = {}
order = Order(u.FindWindowW(None, f"Proof {NAME}"))
WAYS = {"click Save": ("click", "Save"), "Return": ("press", "return"), "Ctrl+S": ("press", "ctrl+s"), "the menu": ("menu", "Actions > Refresh")}
WRITE = lambda n: ("type", "Email", f"ada{n}@example.com")
def act(*steps):
    """What an agent does when it is told that the person is busy."""
    for _ in range(5):
        out = c.act(app.id, *steps)[1]
        if "Try again in a few seconds" not in out: break
        time.sleep(1)
    return out
def one_call(n, way): into(field); return [act(WRITE(n), way)]
def there(n, way): into(field); return [act(WRITE(n)), act(way)]
def came(n, way): order.leave(); a = act(WRITE(n)); into(field); return [a, act(way)]
def gone(n, way): into(field); a = act(WRITE(n)); order.leave(); return [a, act(way)]
def elsewhere(n, way): order.leave(); return [act(WRITE(n)), act(way)]
def keys(*codes):
    for k in codes: u.keybd_event(k, u.MapVirtualKeyW(k, 0), 0, 0)
    for k in reversed(codes): u.keybd_event(k, u.MapVirtualKeyW(k, 0), 2, 0)
    time.sleep(.15)
def middle_of(words):
    """Where the control that shows this is, as Windows knows it."""
    found, main = [], u.FindWindowW(None, f"Proof {NAME}")
    @ctypes.WINFUNCTYPE(t.BOOL, t.HWND, t.LPARAM)
    def each(h, _):
        text = ctypes.create_unicode_buffer(200); u.SendMessageW(t.HWND(h), 13, 200, text)
        if text.value == words: r = t.RECT(); u.GetWindowRect(t.HWND(h), ctypes.byref(r)); found.append(((r.left + r.right) // 2, (r.top + r.bottom) // 2))
        return True
    u.EnumChildWindows(t.HWND(main), each, 0); return found[0]
def by_hand(n, way):
    """The person does all of it: a click in the field, a letter more, and Save."""
    order.leave(); a = act(WRITE(n)); click(*middle_of(f"ada{n}@example.com")); time.sleep(.3); keys(35); keys(0x51)
    if way[0] == "click": click(*middle_of("Save"))
    elif way == WAYS["Return"]: keys(13)
    elif way == WAYS["Ctrl+S"]: keys(17, 0x53)
    else: keys(0x79); time.sleep(.2); keys(40); time.sleep(.2); keys(13)
    return [a, ""]
CASES = [("there, both steps in one call", one_call, "click Save"), ("came between the two", came, "click Save"), *[(what, does, way) for way in ["click Save"] for what, does in (("there", there), ("there for the text, gone for the rest", gone), ("in another app", elsewhere), ("the person does it all by hand", by_hand))]]
try:
    field = find_field(app); n = 0
    for _ in range(ROUNDS):
        for what, does, way in CASES:
            n += 1; before = len(app.rows()); calls = does(n, WAYS[way]); time.sleep(.4); rows = app.rows()[before:]
            saved = [r["value"] for r in rows if r["what"] == "saved"]; new = f"ada{n}@example.com"
            one = saved[-1] if saved else {}; has = lambda key: "the new text" if one[key] == one["email"] and new in one["email"] else "THE OLD TEXT"; got = f"not saved {len(saved)} times" if len(saved) != 1 else has("kept") + (f", by Validating {has('valid')}" if "valid" in one else "")
            table[way, what][got, *["yes" if "field was left" in o else "no" for o in (calls[0], calls[-1])], title()] += 1
            shown.setdefault((way, what, got), (saved, [f"{r['what']} {r['control']} {r['value'] if r['what'] == 'key' else ''}" for r in rows], calls[-1][:700]))
finally: order.close(); app.close(); mcp.stop()
print(f"\n### {NAME}\n\n| By | The person is | The app saved | Told with the text | Told with the save | In front at the end | Times |\n|---|---|---|---|---|---|---|")
for (way, what), of in sorted(table.items()):
    for seen, k in of.items(): print(f"| {way} | {what} | " + " | ".join(seen) + f" | {k} |")
for key, what in shown.items(): print("FIRST", key, *what, sep="\n  ")
