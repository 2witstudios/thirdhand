"""The person's window: covers the others and writes down each key and click it gets."""
import ctypes, json, sys, time, tkinter
ctypes.windll.user32.SetProcessDPIAware(); root = tkinter.Tk(); root.title("The person's"); root.geometry("1000x700+0+0"); root.configure(bg="white")
def say(what, value=""): print(json.dumps({"at": time.time(), "what": what, "value": value}), flush=True)
root.bind("<Key>", lambda e: say("key", e.keysym)); root.bind("<Button-1>", lambda e: say("click", [e.x_root, e.y_root]))
root.update(); u = ctypes.windll.user32; u.GetAncestor.restype = ctypes.c_void_p
say("window", u.GetAncestor(ctypes.c_void_p(root.winfo_id()), 2)); root.focus_force(); root.mainloop()
