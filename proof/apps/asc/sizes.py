"""How big the practice copy's pages are for a look."""
import time

def counts(w, one):
    """How big each page is for a look, once everything is filled in. Past the engine's limits a look is cut, and then the guard is stricter.

    Chrome counts, not thirdhand: a look doesn't say how many things it went through. So this is the page's own part, without
    Chrome's window around it. It comes last, since asking Chrome turns on more of its accessibility than thirdhand does.
    """
    at = f"/apps/{w.app}"
    print("- the practice copy's size, not the real site's. Limits: 4000 things, 300 rows in a table, 60 levels")
    for name, path in [("Apps", "/apps"), *[(p, f"{at}/{p}") for p in ("version", "info", "privacy", "compliance", "review")], ("message", f"{at}/review/{one}")]:
        w.shows(path); time.sleep(1.5); shown = w.look()
        nodes = {n["nodeId"]: n for n in w.chrome("Accessibility.getFullAXTree")["nodes"]}
        role = lambda n: n.get("role", {}).get("value")
        # Pieces of a line of text are Chrome's own business and reach no other program.
        real = [n for n in nodes.values() if not n["ignored"] and role(n) != "InlineTextBox"]
        def above(n):
            while n := nodes.get(n.get("parentId")):
                if not n["ignored"]: yield n
        rows = {}
        for n in real:
            if role(n) in ("row", "option", "listitem", "treeitem") and (box := next(above(n), None)): rows[box["nodeId"]] = rows.get(box["nodeId"], 0) + 1
        size = (len(real), max(rows.values(), default=0), max(len(list(above(n))) for n in real)); assert size[0] > 10, f"{name}: Chrome gave no tree"
        over = [t for t, n, most in zip(("things", "rows", "levels"), size, (4000, 300, 60)) if n > most]
        print(f"size  {name}: {size[0]} things, {size[1]} rows at most in one list, {size[2]} levels; {len(shown.splitlines())} lines in a look;", "over the limit: " + ", ".join(over) if over else "within the limits;", "thirdhand says it was cut" if "(cut short" in shown else "thirdhand doesn't say it was cut", flush=True)
