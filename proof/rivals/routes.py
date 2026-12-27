"""Each tool's fastest route through each job, as its own documentation has it. `setup/routes.md` quotes the lines it follows."""
import json, pathlib, shutil, sys
sys.path[:0] = [str(pathlib.Path(__file__).resolve().parents[1] / "apps")]
from check import WINDOWS, Agent
from server import Server

NAMES = {"winforms": "ProofWinForms", "wpf": "ProofWpf", "winui": "ProofWinUI", "win32": "proof-win32", "appkit": "ProofAppKit", "swiftui": "ProofSwiftUI",
         "electron": "electron" if WINDOWS else "Electron", "web": "chrome" if WINDOWS else "Google Chrome"}
JOBS = {  # name: (app on the Mac, app on Windows)
    "form, native": ("appkit", "winforms"), "form, newer native": ("swiftui", "wpf"), "form, Electron": ("electron", "electron"), "form, page": ("web", "web"),
    "far down a list": ("appkit", "winui"), "menu bar": ("swiftui", "win32"), "a late answer": ("web", "web"), "a dialog": ("electron", "electron"),
    "file picker": ("appkit", "wpf"), "three forms": ("appkit", "winforms")}
PEOPLE = [{"name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "newsletter": True}, {"name": "Grace Hopper", "email": "grace@example.com", "plan": "Enterprise", "newsletter": False},
          {"name": "Alan Turing", "email": "alan@example.com", "plan": "Free", "newsletter": True}]

def forms(job):
    """The forms to save, each with whether its checkbox has to change."""
    was = False
    for p in PEOPLE if job == "three forms" else PEOPLE[:1]: yield p, p["newsletter"] != was; was = p["newsletter"]

class Tool:
    """`command` starts its MCP server. `do` answers with all it was told."""
    command = (); only = None
    def __init__(self): self.s = Server([shutil.which(self.command[0]) or sys.exit(f"no {self.command[0]}"), *self.command[1:]])
    def open(self, app): pass
    def do(self, job, app):
        name = "form" if "form" in job else job.replace(" ", "_"); return getattr(self, name)(job, app)
    def close(self): self.s.close()


class Thirdhand(Tool):
    name = "thirdhand"
    def __init__(self): self.agent = Agent(); self.s = self
        # The same counting as `Server`, over the prototype's own client.
    calls = characters = pictures = 0; about = {"serverInfo": {"name": "thirdhand", "version": "the prototype"}}
    def close(self): self.agent.c.close()
    def act(self, app, *steps):
        self.calls += 1; ok, text = self.agent.act(app, *steps); self.characters += len(text); return text
    def form(self, job, app):
        steps = []
        for p, tick in forms(job): steps += [("type", "Full name", p["name"]), ("type", "Email", p["email"]), ("choose", "Plan", p["plan"]), *([("click", "Newsletter")] if tick else []), ("click", "Save")]
        return self.act(app, *steps)
    def far_down_a_list(self, job, app): return self.act(app, ("click", "Parcel 1150"))
    def menu_bar(self, job, app): return self.act(app, ("menu", "Actions > Refresh"))
    def a_late_answer(self, job, app): return self.act(app, ("click", "Check"), ("wait", "All is well"))
    def a_dialog(self, job, app): return self.act(app, ("click", "Rename…"), ("type", "New name", "Nova"), ("click", "Use this name"))
    def file_picker(self, job, app): return self.act(app, ("click", "Attach…"), ("wait", "Cancel"), ("click", "Cancel"))


class Cua(Tool):
    name = "Cua Driver"; command = ("cua-driver", "mcp", "--legacy-mcp")
    def steps(self, app, *steps): return self.s.call("run_steps", app=NAMES[app.name], steps=list(steps), observe={})[1]
    def form(self, job, app):
        steps = []
        for p, tick in forms(job): steps += [{"set_value": {"name": n, "value": p[k]}} for n, k in (("Full name", "name"), ("Email", "email"), ("Plan", "plan"))] + ([{"click": {"name": "Newsletter"}}] if tick else []) + [{"click": {"name": "Save"}}]
        return self.steps(app, *steps)
    def far_down_a_list(self, job, app): return self.steps(app, {"click": {"name": "Parcel 1150"}})
    def menu_bar(self, job, app):
        import re
        seen = self.s.call("list_windows", pid=int(app.id))[1]; w = re.search(r"window_id: (\d+)", seen)
        return seen + self.s.call("invoke_menu", pid=int(app.id), window_id=int(w[1]), path=["Actions", "Refresh"])[1] if w else seen
    def a_late_answer(self, job, app): return self.steps(app, {"click": {"name": "Check"}, "expect": [{"text": "All is well"}]})
    def a_dialog(self, job, app): return self.steps(app, {"click": {"name": "Rename…"}}, {"wait_for": {"name": "New name"}, "set_value": {"name": "New name", "value": "Nova"}}, {"click": {"name": "Use this name"}})
    def file_picker(self, job, app): return self.steps(app, {"click": {"name": "Attach…"}}, {"wait_for": {"name": "Cancel"}, "click": {"name": "Cancel"}})


class AgentDesktop(Tool):
    name = "agent-desktop"; command = ("agent-desktop", "mcp")
    def batch(self, *commands): return self.s.call("desktop_batch", commands_json=json.dumps([{"command": c, "args": a} for c, a in commands]), stop_on_error=True)[1]
    def find(self, app, *wanted, **where):
        """One batch of `find`, and the refs it gives."""
        text = self.batch(*(("find", {"app": NAMES[app.name], "role": r, "name": n, "exact": True, "first": True, **where}) for r, n in wanted)); refs = []
        def walk(x):
            if isinstance(x, dict):
                if "ref_id" in x: refs.append(x["ref_id"]); return
                for v in x.values(): walk(v)
            elif isinstance(x, list): [walk(v) for v in x]
        try: walk(json.loads(text))
        except ValueError: pass
        return text, refs if len(refs) == len(wanted) else None
    def form(self, job, app):
        text, refs = self.find(app, ("textfield", "Full name"), ("textfield", "Email"), ("combobox", "Plan"), ("checkbox", "Newsletter"), ("button", "Save"))
        if not refs: return text
        name, email, plan, news, save = refs; steps = []
        for p, _ in forms(job): steps += [("set-value", {"ref_id": name, "value": p["name"]}), ("set-value", {"ref_id": email, "value": p["email"]}), ("select", {"ref_id": plan, "value": p["plan"]}), ("check" if p["newsletter"] else "uncheck", {"ref_id": news}), ("click", {"ref_id": save})]
        return text + self.batch(*steps)
    def press(self, app, role, name, *then, **where):
        text, refs = self.find(app, (role, name), **where); return text + self.batch(("click", {"ref_id": refs[0]}), *then) if refs else text
    def far_down_a_list(self, job, app): return self.press(app, "listitem", "Parcel 1150")
    def menu_bar(self, job, app): return self.press(app, "menuitem", "Refresh", **({} if WINDOWS else {"surface": "menubar"}))
    def a_late_answer(self, job, app): return self.press(app, "button", "Check", ("wait", {"text": "All is well", "app": NAMES[app.name], "timeout": 3000}))
    def a_dialog(self, job, app):
        text = self.press(app, "button", "Rename…"); more, refs = self.find(app, ("textfield", "New name"), ("button", "Use this name"))
        return text + more + (self.batch(("set-value", {"ref_id": refs[0], "value": "Nova"}), ("click", {"ref_id": refs[1]})) if refs else "")
    def file_picker(self, job, app): return self.press(app, "button", "Attach…", ("wait", {"surface": "any", "app": NAMES[app.name], "timeout": 5000})) + self.press(app, "button", "Cancel")


class Playwright(Tool):
    """It works in a browser of its own, so opening the page there is what opening the app is for the others: seen by the person, not counted."""
    name = "Playwright MCP"; command = ("playwright-mcp",); only = ("form, page", "a late answer")
    def open(self, app): self.s.call("browser_navigate", url=f"http://127.0.0.1:{app.server.server_port}/"); self.s.calls = self.s.characters = 0
    def code(self, body): return self.s.call("browser_run_code_unsafe", code=f"async (page) => {{ {body} }}")[1]
    def form(self, job, app):
        p = PEOPLE[0]; return self.code(f"""await page.getByLabel('Full name').fill('{p["name"]}'); await page.getByLabel('Email').fill('{p["email"]}');
            await page.getByLabel('Plan').selectOption('{p["plan"]}'); await page.getByLabel('Newsletter').check(); await page.getByRole('button', {{ name: 'Save' }}).click()""")
    def a_late_answer(self, job, app): return self.code("await page.getByRole('button', { name: 'Check' }).click(); const p = page.getByText('All is well'); await p.waitFor(); return p.textContent()")

class PlaywrightUnseen(Playwright): name = "Playwright MCP, --headless"; command = ("playwright-mcp", "--headless")

TOOLS = {"thirdhand": Thirdhand, "cua": Cua, "agent-desktop": AgentDesktop, "playwright": Playwright, "playwright-headless": PlaywrightUnseen}
