import tkinter as tk
r = tk.Tk(); r.title("Probe Tk"); r.geometry("360x200+20+20")
a = tk.Entry(r); a.insert(0, "words"); a.place(x=60, y=20, width=200, height=24)
b = tk.Entry(r, show="*"); b.insert(0, "words"); b.place(x=60, y=60, width=200, height=24)
r.mainloop()
