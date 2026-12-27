"""The person's window: covers the others and writes down each key and click it gets, and of a button or the wheel
which it was, the keys held with it, and the mark its sender gave it."""
import ctypes, json, sys, time, tkinter
u = ctypes.windll.user32; u.SetProcessDPIAware(); root = tkinter.Tk(); root.title("The person's"); root.geometry("1000x700+0+0"); root.configure(bg="white")
u.GetMessageExtraInfo.restype = ctypes.c_size_t
def say(what, value=""): print(json.dumps({"at": time.time(), "what": what, "value": value}), flush=True)
def mouse(what, e, button): say("mouse", [what, button, [k for k, bit in (("Shift", 1), ("Control", 4), ("Alt", 0x20000)) if e.state & bit], u.GetMessageExtraInfo(), e.x_root, e.y_root])
def down(e, double=False):
    if e.num == 1: say("click", [e.x_root, e.y_root])
    mouse("down", e, e.num); double and mouse("double", e, e.num)
root.bind("<Key>", lambda e: say("key", e.keysym)); root.bind("<MouseWheel>", lambda e: mouse("wheel", e, 0))
for b in (1, 3): root.bind(f"<Button-{b}>", down); root.bind(f"<Double-Button-{b}>", lambda e: down(e, True)); root.bind(f"<ButtonRelease-{b}>", lambda e: mouse("up", e, e.num))
root.update(); u.GetAncestor.restype = ctypes.c_void_p
say("window", u.GetAncestor(ctypes.c_void_p(root.winfo_id()), 2)); root.focus_force(); root.mainloop()
