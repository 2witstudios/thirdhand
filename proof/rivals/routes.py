"""Each tool's fastest route through each job, as its own documentation has it. `setup/routes.md` quotes the lines it follows."""
import json, os, pathlib, re, shutil, struct, sys, tempfile, time
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parents[1] / "apps")]
from check import WINDOWS, Agent
from jobs import PEOPLE, forms
from server import Server

NAMES = {"winforms": "ProofWinForms", "wpf": "ProofWpf", "winui": "ProofWinUI", "win32": "proof-win32", "appkit": "ProofAppKit", "swiftui": "ProofSwiftUI",
         "electron": "electron" if WINDOWS else "Electron", "web": "chrome" if WINDOWS else "Google Chrome"}
JOBS = {  # name: (app on the Mac, app on Windows)
    "form, native": ("appkit", "winforms"), "form, newer native": ("swiftui", "wpf"), "form, Electron": ("electron", "electron"), "form, page": ("web", "web"),
    "far down a list": ("appkit", "winui"), "menu bar": ("swiftui", "win32"), "a late answer": ("web", "web"), "a dialog": ("electron", "electron"),
    "file picker": ("appkit", "wpf"), "three forms": ("appkit", "winforms"),
    # Added after the first results, and only for the Mac: README.md says why.
    "radio of its own": ("web", "web")}
PAGES = {"radio of its own": "own.html"}

class Tool:
    """`command` starts its MCP server. `do` answers with all it was told."""
    command = (); only = None
    refusal = None  # what its answer says when it won't do something from behind, by design
    def __init__(self): self.s = Server([shutil.which(self.command[0]) or sys.exit(f"no {self.command[0]}"), *self.command[1:]])
    def open(self, app): pass
    def do(self, job, app):
        name = "form" if "form" in job else job.replace(" ", "_"); return getattr(self, name)(job, app)
    def close(self): self.s.close()
    def begin(self): self.ways, self.first, self.before = [], None, (time.perf_counter(), self.s.calls)
    def again(self):
        """Every route says so where an answer was a no and it goes on all the same: here its first try ended."""
        if not self.first: self.first = {"ms": round((time.perf_counter() - self.before[0]) * 1000), "calls": self.s.calls - self.before[1]}
    def trace(self): return []  # what ours says of its own steps since the last time
    def questions(self):
        """What it wanted to ask the person since the last time, through the client. Our two have a window of their own for it."""
        said, self.s.asked = self.s.asked, []; return said
    def one_after_another(self, app, *ways, until="chosen"):
        """Each way its guide has, in its guide's order, until the control has changed. Whether it has is the app's record's to say: any tool sees it by another look. `ways` keeps what became of each."""
        text = ""
        for i, (name, way) in enumerate(ways):
            if i: self.again()
            text += way(); took = bool(app.told(until, seconds=1.5)); self.ways.append(f"{name}: {'took' if took else 'nothing'}")
            if took: break
        return text


class Thirdhand(Tool):
    name = "thirdhand, prototype"
    def __init__(self): self.agent = Agent(); self.s = self
        # The same counting as `Server`, over the prototype's own client.
    calls = characters = pictures = 0; about = {"serverInfo": {"name": "thirdhand", "version": "the prototype"}}; asked = ()
    def close(self): self.agent.c.close()
    FAILED = r"step (\d+) \(.*?\) failed: (.*)"; past = False
    def act(self, app, *steps):
        """If its answer says to try again or to look again, it gets that, from the step that failed on, as the others get what their guides say: four tries in all."""
        text, steps, tries = "", list(steps), 0
        while steps:
            more = self.once(app, *steps); text += more; failed = re.search(self.FAILED, more); tries += 1
            if not failed: break
            wait, steps = "Look again in a moment" in more, steps[int(failed[1]) - 1:]; self.again()
            if tries < 4 and (wait or "Try again in a few seconds" in failed[2]): text += self.look(app) if wait else time.sleep(3) or ""
            elif self.past: self.ways.append(f"FAILED {' '.join(steps[0])}: {failed[2]}"); steps, tries = steps[1:], 0
            else: break
        return text
    def look(self, app): self.calls += 1; text = self.agent.look(app)[1]; self.characters += len(text); return text
    def once(self, app, *steps):
        self.calls += 1; ok, text = self.agent.act(app, *steps); self.characters += len(text); self.asked = [*self.asked, *re.findall(r"the person didn't allow (.*)", text)]; return text
    def form(self, job, app):
        steps = []
        for p, tick in forms(job): steps += [("type", "Full name", p["name"]), ("type", "Email", p["email"]), ("choose", "Plan", p["plan"]), *([("click", "Newsletter")] if tick else []), ("click", "Save")]
        return self.act(app, *steps)
    def far_down_a_list(self, job, app): return self.act(app, ("click", "Parcel 1150"))
    def menu_bar(self, job, app): return self.act(app, ("menu", "Actions > Refresh"))
    def a_late_answer(self, job, app): return self.act(app, ("click", "Check"), ("wait", "All is well"))
    def a_dialog(self, job, app): return self.act(app, ("click", "Rename…"), ("type", "New name", "Nova"), ("click", "Use this name"))
    def file_picker(self, job, app): return self.act(app, ("click", "Attach…"), ("wait", "Cancel"), ("click", "Cancel"))
    def radio_of_its_own(self, job, app): return self.one_after_another(app, ("the control", lambda: self.act(app, ("click", "Own two"))))


class ThirdhandNew(Thirdhand):
    """What is to be released: server, engine and hands as they are in `crates`, spoken to as any agent does. The jobs and the words are the prototype's."""
    name = "thirdhand, new"
    def __init__(self):
        # What it is told of ours: that this machine is hosted, without which it does nothing, and to say what it does step by step. That never has what an app shows.
        self.asked = pathlib.Path(tempfile.mkdtemp()) / "asked"; self.said = self.asked.with_name("trace"); self.told = 0
        self.s = Server([str(pathlib.Path(__file__).resolve().parent / "new/target/release" / ("thirdhand-new" + ".exe" * WINDOWS))], errors=self.said, RUNNER_ENVIRONMENT=os.environ["RUNNER_ENVIRONMENT"], ASKED=str(self.asked), THIRDHAND_TRACE="1")
    def trace(self): lines = self.said.read_text("utf-8", "replace").splitlines(); new, self.told = lines[self.told:], len(lines); return new
    def close(self): self.s.close()
    def questions(self): said = self.asked.read_text("utf-8").splitlines() if self.asked.exists() else []; self.asked.unlink(missing_ok=True); return said
    FAILED = r"(?m)^(\d+)\. FAILED: (.*)"
    def look(self, app): return self.s.call("look", app=app.id)[1]
    def once(self, app, *steps): return self.s.call("act", app=app.id, steps=[dict(zip(("do", "target", "text"), s)) for s in steps])[1]


class Cua(Tool):
    extra = {}; name = "Cua Driver"; refusal = "popup_menu_would_raise_window"; command = ("cua-driver", "mcp", "--legacy-mcp")
    FIELD, LIST, POPUP = ("Edit", "List", "ComboBox") if WINDOWS else ("AXTextField", "AXTable", "AXPopUpButton")
    def steps(self, app, *steps, look="Saved"):
        """It stops at the first failure, also when the person changes windows meanwhile. Its guide: steps before a failure did run, those after it did not. So it goes on from there."""
        text, steps = "", list(steps)
        for _ in range(4):
            self.wanted = steps  # what the last of these calls was given
            ok, more = self.s.call("run_steps", app=NAMES[app.name], steps=steps, observe={"query": look}, **self.extra); text += more
            failed = re.search(r"step (\d+) of \d+ failed", more)
            # Of a text it stopped typing halfway it says that the field "may hold part of the text", and its skill: "Reobserve before retrying". The same answer has the window as it is then.
            if not failed or not any(why in more for why in ("input interrupted", "it may hold part of the text")): break
            self.again()
            steps = steps[int(failed[1]) - 1:]
        return text
    def plan_from_a_list(self, option): return [{"click": {"role": self.POPUP, "name": "Plan"}}, {"click": {"name": option}}]
    def field(self, name, value): return {"set_value": {"role": self.FIELD, "name": name, "value": value}}
    def form(self, job, app):
        steps = []
        for p, tick in forms(job):
            # Of these it says: "if the app did not react, click the combo box and then the option".
            plan = self.plan_from_a_list(p["plan"]) if WINDOWS and app.name != "winforms" else [{"set_value": {"role": self.POPUP, "name": "Plan", "value": p["plan"]}}]
            steps += [self.field("Full name", p["name"]), self.field("Email", p["email"]), *plan, *([{"click": {"name": "Newsletter"}}] if tick else []), {"click": {"name": "Save"}}]
        return self.steps(app, *steps)
    def far_down_a_list(self, job, app):
        if not WINDOWS:
            # Of this row it says: "it cannot be targeted by name or token. Click it by pixel x,y read from the window's screenshot; toolkits that ignore background clicks also need delivery_mode:"foreground"".
            front = [("a point, in front", lambda: self.point(app, delivery_mode="foreground"))] if self.extra else []
            return self.one_after_another(app, ("the control", lambda: self.steps(app, {"click": {"name": "Parcel 1150"}}, look="Parcel 1150")), ("a point, from behind", lambda: self.scrolled(app) + self.point(app)), *front, until="selected")
        # That list has only the rows in view. "Loops, branches or retries: one `run_script` call."
        return self.s.call("run_script", script=f"""const app = await cua.getApp({{pid: {app.id}}});
            for (let i = 0; i < 60; i++) {{ if ((await app.query({{name: "Parcel 1150"}})).length) return await app.click({{role: "ListItem", name: "Parcel 1150"}}); await app.scroll({{role: "List", name: "Parcels"}}, "down", 10); }}
            return "not found";""")[1]
    def menu_bar(self, job, app):
        seen = self.s.call("list_windows", pid=int(app.id))[1]; w = re.search(r"window_id: (\d+)", seen)
        if not w: return seen
        ok, text = self.s.call("invoke_menu", pid=int(app.id), window_id=int(w[1]), path=["Actions", "Refresh"])
        if not ok:
            # "Read the window to see the exact menu titles, then retry with them."
            self.again(); text += (read := self.s.call("get_window_state", pid=int(app.id), window_id=int(w[1]))[1]); title = next((t for t in re.findall(r'MenuItem "([^"]*)"', read) if "Actions" in t), None)
            if title: ok, more = self.s.call("invoke_menu", pid=int(app.id), window_id=int(w[1]), path=[title, "Refresh"]); text += more
        return seen + text + ("" if ok else self.steps(app, {"click": {"role": "MenuItem", "name": "Actions"}}, {"click": {"role": "MenuItem", "name": "Refresh"}}, look="Refresh"))
    def a_late_answer(self, job, app): return self.steps(app, {"click": {"name": "Check"}, "expect": [{"text": "All is well"}]}, look="All is well")
    def a_dialog(self, job, app): return self.steps(app, {"click": {"name": "Rename…"}}, {"wait_for": {"role": self.FIELD, "name": "New name"}, **self.field("New name", "Nova")}, {"click": {"name": "Use this name"}}, look="Renamed")
    def file_picker(self, job, app): return self.steps(app, {"click": {"name": "Attach…"}}, {"wait_for": {"name": "Cancel"}, "click": {"name": "Cancel"}}, look="Attach")
    def window(self, app):
        """What it said, and the number of the app's window."""
        text = self.s.call("list_windows", pid=int(app.id))[1]; w = re.search(r"window_id: (\d+)", text); return text, w and int(w[1])
    def at_point(self, app, tool, **more):
        """Its x and y are pixels of its last picture of the window, which it can write to a file."""
        text, w = self.window(app); file = pathlib.Path(tempfile.mkdtemp()) / "window.png"
        if not w: return text
        text += self.s.call("get_window_state", pid=int(app.id), window_id=w, screenshot_out_file=str(file))[1]
        if not file.exists(): return text + f" [it made no picture, so there was no point to click: {json.dumps(self.s.structured.get('screenshot_error'))}]"
        at = place(app); scale = struct.unpack(">I", file.read_bytes()[16:20])[0] / at["width"]; self.s.pictures += 1
        return text + self.s.call(tool, pid=int(app.id), window_id=w, x=round(at["x"] * scale), y=round(at["y"] * scale), **more)[1]
    def point(self, app, **more): return self.at_point(app, "click", **more)
    def scrolled(self, app):
        """Its `scroll` "sends a real wheel event at that point", a notch for each `amount`. As one who reads the rows in each picture, it scrolls less as it comes near."""
        text = ""; notches, was = 10, None
        for _ in range(12):
            to = place(app)["to go"]
            if not to: break
            if was is not None and was != to: notches = min(50, max(1, round(abs(to) * notches / abs(was - to))))
            was = to; text += self.at_point(app, "scroll", direction="down" if to > 0 else "up", amount=notches); time.sleep(.3)
        return text
    def radio_of_its_own(self, job, app):
        # "Escalate in order: AX element_token, background pixel, foreground, checking state between rungs".
        front = [("a point, in front", lambda: self.point(app, delivery_mode="foreground"))] if self.extra else []
        return self.one_after_another(app, ("the control", lambda: self.steps(app, {"click": {"name": "Own two"}}, look="Own two")), ("a point, from behind", lambda: self.point(app)), *front)


class CuaInFront(Cua):
    """From behind it can't send Chrome a key, says so, and offers this: "set \"foreground_fallback\":true on run_steps (the window is activated and the pointer may move)".
    On a Mac it does work in pages from behind, and it is a native pop-up it won't open there."""
    name = "Cua Driver, allowed the front"; refusal = None  # what it would decline from behind it may do in front
    extra = {"foreground_fallback": True}; only = ("form, Electron", "form, page") if WINDOWS else ("form, native", "form, newer native", "three forms", "far down a list", "radio of its own")
    def plan_from_a_list(self, option): return [{"press_key": {"role": self.POPUP, "name": "Plan", "key": option[0].lower()}}]
    def form(self, job, app):
        # On a Mac it says of the pop-up: "If the user agrees to this window coming forward, call bring_to_front".
        if WINDOWS: return self.form_on_windows(job, app)
        text = more = super().form(job, app)
        for _ in range(3):  # the person may take their window back between two forms, and then it says so again
            failed = re.findall(r"step (\d+) of \d+ failed", more)
            if not failed or Cua.refusal not in more: break
            self.again(); seen, w = self.window(app); text += seen
            if not w: break
            text += self.s.call("bring_to_front", pid=int(app.id), window_id=w)[1]; more = self.steps(app, *self.wanted[int(failed[-1]) - 1:]); text += more
        return text
    def form_on_windows(self, job, app):
        """"input may have been sent, but restoring focus failed" names no step. Its skill: "obtain fresh state before any further action". What the app has by then, any look shows: the rest is done again."""
        text = more = super().form(job, app); p = PEOPLE[0]
        for _ in range(3):
            if "restoring focus failed" not in more or app.told("saved", seconds=.5): break
            self.again(); has = {r["control"]: r["value"] for r in app.rows() if r["what"] == "changed"}; seen, w = self.window(app); text += seen
            if w: text += self.s.call("get_window_state", pid=int(app.id), window_id=w)[1]
            rest = [(("Full name", p["name"]), [self.field("Full name", p["name"])]), (("Email", p["email"]), [self.field("Email", p["email"])]), (("Plan", p["plan"]), self.plan_from_a_list(p["plan"])), (("Newsletter", True), [{"click": {"name": "Newsletter"}}])]
            more = self.steps(app, *(s for (control, value), steps in rest if has.get(control) != value for s in steps), {"click": {"name": "Save"}}); text += more
        return text

def place(app):
    """Where to click in the window, as one who sees it would know: the app's own word for it. In a list also how many rows there are to go until the wanted one is seen."""
    at = [r["value"] for r in app.rows() if r["what"] == "place"][-1]
    if "first" not in at: return {**at, "to go": 0}
    row = 1150 - at["first"]; return {**at, "y": at["y"] + min(max(row, 0), at["rows"] - 1) * at["height"], "to go": 0 if 0 <= row < at["rows"] else row if row < 0 else row - at["rows"] + 1}


class AgentDesktop(Tool):
    name = "agent-desktop"; command = ("agent-desktop", "mcp"); refusal = "POLICY_DENIED"
    def batch(self, *commands): return self.s.call("desktop_batch", commands_json=json.dumps([{"command": c, "args": a} for c, a in commands]), stop_on_error=True)[1]
    def find(self, app, *wanted, **where):
        """One batch of `find`, and its refs. Its guide: a sparse or incomplete read needs another observation, and isn't absence."""
        text, at = "", {} if "window_id" in where else {"app": NAMES[app.name]}
        for _ in range(4):
            more = self.batch(*(("find", {**at, "role": r, "name": n, "exact": True, "first": True, **where}) for r, n in wanted)); text += more
            refs = [ref(more, n) for _, n in wanted]
            if all(refs): return text, refs
            self.again()
            if "--force-electron-a11y" in more: break
        # Its own suggestion for a page it finds too thin, as one with only a dialog in it.
        if "--force-electron-a11y" in text:
            more = self.s.call("desktop_snapshot", app=NAMES[app.name], interactive_only=True, force_electron_a11y=True)[1]; text += more; refs = [ref(more, n) for _, n in wanted]
        return text, refs if all(refs) else None
    def form(self, job, app):
        text, refs = self.find(app, ("textfield", "Full name"), ("textfield", "Email"), ("combobox", "Plan"), ("checkbox", "Newsletter"), ("button", "Save"))
        if not refs: return text
        name, email, plan, news, save = refs; steps, at = [], 0
        for p, _ in forms(job): steps += [("set-value", {"ref_id": name, "value": p["name"]}), ("set-value", {"ref_id": email, "value": p["email"]}), ("select", {"ref_id": plan, "value": p["plan"]}),
                                          ("check" if p["newsletter"] else "uncheck", {"ref_id": news}), ("click", {"ref_id": save})]
        while at < len(steps):
            done = self.batch(*steps[at:]); text += done; failed = stopped(done)
            if failed is None: break
            at += failed; to = steps[at][1]
            if to["ref_id"] != plan: break
            self.again(); more, way = self.choose(app, **to); text += more
            if not way: break
            if way == "set-value": steps = [(way, a) if c == "select" else (c, a) for c, a in steps]
            at += 1
        return text
    def choose(self, app, ref_id, value):
        """After a choice that failed its guide says "read live state first", then "a semantic value write may work instead when it matches the user's task", and its answers "target an element with
        the needed semantic action in a fresh snapshot". So: a look, the value, a look, the option itself, a look. Answers with all it was told, and with the way that did it."""
        text = ""
        for way in ("it was chosen", "set-value", "the option"):
            if way == "set-value": text += self.batch((way, {"ref_id": ref_id, "value": value}))
            if way == "the option":
                option = next((n for n in named(read, value) if does(n)), None)
                if not option: break
                text += self.batch((does(option)[0], {"ref_id": option["ref_id"]}))
            read = self.snapshot(app); text += read
            if any(n.get("value") == value for n in named(read, "Plan")): return text, way
        return text, None
    def snapshot(self, app): return self.s.call("desktop_snapshot", app=NAMES[app.name], interactive_only=True)[1]
    def advertised(self, app, name):
        """What it answers where a control doesn't do what was wanted: "Use an action the element advertises (see available_actions in a fresh snapshot)"."""
        self.again(); text = read = self.snapshot(app); element = next(iter(named(read, name)), {})
        for action in does(element):
            text += (more := self.batch((action, {"ref_id": element["ref_id"]})))
            if stopped(more) is None: break
        return text
    def press(self, app, role, name, *then, **where):
        text, refs = self.find(app, (role, name), **where)
        if not refs: return text
        done = self.batch(("click", {"ref_id": refs[0]}), *then); text += done
        if stopped(done) != 0: return text
        if "run 'scroll-to' on its ref" in done:  # "Then take a fresh snapshot and retry the action."
            self.again(); text += self.batch(("scroll-to", {"ref_id": refs[0]})); more, refs = self.find(app, (role, name), **where); return text + more + (self.batch(("click", {"ref_id": refs[0]}), *then) if refs else "")
        return text + (self.advertised(app, name) if "available_actions" in done else "")
    def far_down_a_list(self, job, app):
        # "`select @list "<name>"` reaches a far row by name when the list exposes the item container pattern."
        if not WINDOWS: return self.press(app, "row", "Parcel 1150")
        text, refs = self.find(app, ("listbox", "Parcels")); text += self.batch(("select", {"ref_id": refs[0], "value": "Parcel 1150"})) if refs else ""
        return text + self.press(app, "option", "Parcel 1150") if "The item was realized" in text else text  # the list has made the row by then
    def menu_bar(self, job, app):
        if not WINDOWS: return self.press(app, "menuitem", "Refresh", surface="menubar")
        text = self.press(app, "menuitem", "Actions"); return text if self.refusal in text else text + self.press(app, "menuitem", "Refresh", surface="menu")
    def a_late_answer(self, job, app): return self.press(app, "button", "Check", ("wait", {"text": "All is well", "app": NAMES[app.name], "timeout": 3000}))
    def a_dialog(self, job, app):
        text = self.press(app, "button", "Rename…"); more, refs = self.find(app, ("textfield", "New name"), ("button", "Use this name"))
        return text + more + (self.batch(("set-value", {"ref_id": refs[0], "value": "Nova"}), ("click", {"ref_id": refs[1]})) if refs else "")
    def file_picker(self, job, app):
        text = self.press(app, "button", "Attach…")
        if self.refusal in text: return text
        # The answer to the click names the windows there are after it, the new one first. "With none, put `wait --event window-opened`": only if it isn't among them yet.
        opened = [w for w, title in re.findall(r'"id":"(w-\d+)","title":"([^"]*)"', text) if not title.startswith("Proof")]
        if not opened: text += (more := self.batch(("wait", {"event": "window-opened", "app": NAMES[app.name], "timeout": 5000}))); opened = re.findall(r'"id":"(w-\d+)"', more)
        # Two windows now: "Retry with --window-id <id>, using an id from error.details.candidates and no --app."
        return text + (self.press(app, "button", "Cancel", window_id=opened[0]) if opened else self.press(app, "button", "Cancel"))
    def radio_of_its_own(self, job, app):
        # "Prefer a semantic ref action over coordinates, and `check` or `uncheck` over `toggle` or `click`: they verify the state."
        def control():
            text, refs = self.find(app, ("radiobutton", "Own two")); done = self.batch(("check", {"ref_id": refs[0]})) if refs else ""
            return text + done + (self.advertised(app, "Own two") if "available_actions" in done else "")
        def point():
            text = self.batch(("list-windows", {"app": NAMES[app.name]})); w = re.search(r"w-\d+", text); at = place(app)
            return text + (self.batch(("mouse-click", {"window_id": w[0], "window_xy": f"{at['x']:.0f},{at['y']:.0f}"})) if w else "")
        return self.one_after_another(app, ("the control", control), ("a point, from behind", point))

DOES = {"Click": "click", "Toggle": "toggle", "Select": "select", "Expand": "expand"}  # of the actions agent-desktop says an element has, those that do something, and their commands

def named(text, name):
    """The things with this name in an answer of agent-desktop's, first to last."""
    def walk(x):
        if isinstance(x, dict):
            if x.get("name") == name and "ref_id" in x: yield x
            x = list(x.values())
        if isinstance(x, list):
            for v in x: yield from walk(v)
    try: return list(walk(json.loads(text)))
    except ValueError: return []

def does(element): return [DOES[a] for a in element.get("available_actions", ()) if a in DOES]

def ref(text, name): return next((x["ref_id"] for x in named(text, name)), None)

def stopped(text):
    """Which of a batch's commands failed, and so was its last. None if all worked."""
    try: return next((r["index"] for r in json.loads(text)["data"]["results"] if not r["ok"]), None)
    except (ValueError, KeyError): return 0


class Playwright(Tool):
    """It works in a browser of its own, so opening the page there is what opening the app is for the others: seen by the person, not counted."""
    name = "Playwright MCP"; command = ("playwright-mcp",); only = ("form, page", "a late answer", "radio of its own")
    def open(self, app): self.s.call("browser_navigate", url=f"http://127.0.0.1:{app.server.server_port}/"); self.s.calls = self.s.characters = 0
    def code(self, body): return self.s.call("browser_run_code_unsafe", code=f"async (page) => {{ {body} }}")[1]
    def form(self, job, app):
        p = PEOPLE[0]; return self.code(f"""await page.getByLabel('Full name').fill('{p["name"]}'); await page.getByLabel('Email').fill('{p["email"]}');
            await page.getByLabel('Plan').selectOption('{p["plan"]}'); await page.getByLabel('Newsletter').check(); await page.getByRole('button', {{ name: 'Save' }}).click()""")
    def a_late_answer(self, job, app): return self.code("await page.getByRole('button', { name: 'Check' }).click(); const p = page.getByText('All is well'); await p.waitFor(); return p.textContent()")
    def radio_of_its_own(self, job, app): return self.one_after_another(app, ("the control", lambda: self.code("await page.getByRole('radio', { name: 'Own two' }).click()")))

class PlaywrightUnseen(Playwright): name = "Playwright MCP, --headless"; command = ("playwright-mcp", "--headless")

TOOLS = {"thirdhand": Thirdhand, "thirdhand-new": ThirdhandNew, "cua": Cua, "cua-in-front": CuaInFront, "agent-desktop": AgentDesktop, "playwright": Playwright, "playwright-headless": PlaywrightUnseen}
