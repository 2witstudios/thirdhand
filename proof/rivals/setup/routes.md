# What each route follows

Lines of the makers' own documentation, read on 2026-12-27. `../routes.py` does what they say.

**Cua Driver** 0.86.0, the version its installer gave that day. Its server's own instructions: "Act through `run_steps({steps:[{tool,args}],observe:{}})`, even for one step, batching actions: stops at the first failure, returns what changed." The description of `run_steps`: "For controls revealed by earlier steps, use `role` and/or `name` for a fresh lookup"; "`wait_for` polls before the action and `expect` after it"; "With `app` alone the frontmost window is used." So each job is one call. `mcp --legacy-mcp`, because `run_steps` is only there: the default server has three tools, sends a picture with every look, and takes at most 12 actions. Menus: "For a known native menu path, use `invoke_menu`".

**agent-desktop** 1.4.1. Its skill `desktop`: "Targeting: use `find` when the role or name is known"; "Fewer round trips: when you already know the next steps, send them in one `batch`". So each job is one batch of `find` and one of actions. Refs have to come from an observation, so it can't be one call.

- It never opens a list, a menu or a dialog from behind unless it is told it may be seen: "Headless menu-opening and dialog-opening actions can refuse before delivery. A label ending in an ellipsis predicts a dialog"; "Stop on a headed-only refusal rather than changing mode"; and "Never add `--headed` on your own". Where a job ends in such a refusal, it is "not for this".

**Playwright MCP**, the newest on npm. "Standard config works in most of the tools": `npx @playwright/mcp@latest`, which opens a browser that is seen. Its `browser_run_code_unsafe` is there by default and takes a whole job in one call, so that is its fastest route; `browser_fill_form` and `browser_click` would be two or more. Also run with its own option `--headless`. It works in a browser of its own, not the person's, and only in pages.

Not scored: Cua Driver can also open a browser of its own for a page (`browser_prepare`, `isolated_new`). The jobs are about the page that is open in the person's Chrome; Playwright MCP stands for the tools that bring their own.

**The radio of a page's own** (the eleventh job), by the documentation of 2026-12-27. Cua Driver, `click`: "Escalate in order: AX element_token, background pixel, foreground, checking state between rungs"; the last only for the one that is allowed the front. agent-desktop: "Prefer a semantic ref action over coordinates, and `check` or `uncheck` over `toggle` or `click`: they verify the state"; then `mouse-click --window-id <id> --window-xy X,Y`, which "is headless". Playwright MCP: a click by role and name.

## Where an answer names the way on

Followed since 2026-12-28, up to four tries like everything else. Before, the routes left these out, and `../README.md` says which results that made worse. The quotes are from the tools' own answers, kept in `../results/`, and from their skills.

**agent-desktop**
- A row off the screen: "run 'scroll-to' on its ref", "Then take a fresh snapshot and retry the action."
- A choice that failed: "read live state first", then "a semantic value write may work instead when it matches the user's task", then "target an element with the needed semantic action in a fresh snapshot".
- A control that doesn't do what was wanted: "Use an action the element advertises (see available_actions in a fresh snapshot)".

**Cua Driver**
- A row that has no name to click: "Click it by pixel x,y read from the window's screenshot; toolkits that ignore background clicks also need delivery_mode:\"foreground\"". The last only for the one that is allowed the front. Until the row is in the picture, its `scroll`, which "sends a real wheel event at that point".
- A menu it doesn't find: "Read the window to see the exact menu titles, then retry with them."
  If that doesn't find it either, the route clicks the menu open and then the item, by the names in that same look. Its answers don't say to do this. It is our choice, so that the job isn't given up, and an open menu takes the person's keys.
- A text it stopped typing halfway: the field "may hold part of the text", and its skill has "Reobserve before retrying". The same answer has the window as it is then. The route goes on with `set_value`, which replaces what is in the field.
- "input may have been sent, but restoring focus failed", which names no step: its skill has "obtain fresh state before any further action". So a look, and then what the form doesn't have yet.
- On the Mac, a pop-up it won't open from behind: "If the user agrees to this window coming forward, call bring_to_front". Only for the one that is allowed the front, and up to three times in a form, because its answer says so again whenever the person has taken their window back. Until 2026-12-28 the route did it once. Its documentation: "Persistently activate an app and leave it in the foreground." It names no call that gives the front back, so the route never does.
