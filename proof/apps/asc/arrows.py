"""Throwaway: the arrow keys after a click on a row that the page draws, each answer word for word. `arrows.py <asc> <thirdhand> <name>`"""
import pathlib, sys, time
import thirdhand as t
t.Agent.PROGRAM = pathlib.Path(sys.argv[2]).resolve(); name = sys.argv[3]
w = t.Walk(sys.argv[1])
def does(title, *steps):
    n = len(w.rows()); q = len(w.agent.questions()); trace = len(w.agent.errors.read_text("utf-8", "replace").splitlines()); was = t.chosen(w); began = time.time()
    ok, out = w.act(*steps); took = time.time() - began; time.sleep(.7)
    print(f"\n### {name}, {t.MODE}: {title} ({took:.1f} s)\nchosen before: {was}; after: {t.chosen(w)}\nanswer, ok={ok}:\n{out}\nasked: {[l.split(chr(9))[-1][:160] for l in w.agent.questions()[q:]]}\nthe page was told:")
    for r in w.rows()[n:]:
        if r["what"] in ("key", "selected", "front", "front lost", "pressed", "broken"): print(f"  {r['at'] / 1e6 - began:7.3f} {r['what']} {r['control']} {r['value']}")
    print("the hands' own record:"); print("\n".join("  " + l for l in w.agent.errors.read_text("utf-8", "replace").splitlines()[trace:][:60]), flush=True)
down = ("press", "down")
focus = lambda when: print(f"the page's focus {when}:", w.person("const e = document.activeElement; return [e.tagName, e.getAttribute('role'), e.getAttribute('aria-label'), e.textContent.slice(0, 40)]"), flush=True)
try:
    # The same steps before it as in the walk: "Create" on the empty form takes the focus off the form's first box.
    print(t.opens_the_new_app_form(w)[0], t.reads_every_mistake_at_once(w)[0], t.chooses_a_language_in_view(w)[0], t.chooses_a_language_out_of_view(w)[0])
    does("click a row, then 29 times down, in one call, as in the walk", ("click", "ar-SA"), *[down] * 29)
    does("one more down, in a call of its own", down)
    does("click a row", ("click", "de-DE"))
    does("three times down, in a call after it", down, down, down)
    # Last, since asking Chrome could change something.
    focus("now")
finally: w.close()
