# Findings (Windows prototype)

One Windows 11 PC, Claude Sonnet 5.6, 2026-12-25. **[M]** measured, **[G]** guessed. Tried only on our own test apps and Calculator, so the numbers show progress, not standing against other tools.

## Timings

| Job, 3 runs each | Seconds | Turns | Right | Mac |
|---|---|---|---|---|
| Form | 6.9, 7.3, 7.4 | 4 | 3 of 3 | |
| Calculator, 1234 × 56 | 4.7, 4.9, 4.9 | 3 | 3 of 3 | |
| 4 of 60 look-alike orders | 8.0, 8.4, 8.8 | 3 | 3 of 3 | 10.0 s, 4 turns |
| Six settings over three tabs | 8.9, 13.5, 13.9 | 6–8 | 3 of 3 | 12.1 s, 6–8 turns |
| Six contacts, one refused | 16.2, 16.8, 18.0 | 5 | 3 of 3 | 18.1 s, 5 turns |
| Edit and save in Notepad | not run | | | |

[M] The five jobs ran side by side. They ran before the "stay behind" fix below, which adds about 0.15 s to eight clicks, and before the later settings runs. Mac figures are from `FINDINGS.md`; different machine, so compare the turns, not the seconds.

- [M] Most of a job is the model writing. thirdhand itself took 0.1–0.6 s a call, 1–3 s for the long batches.
- [M] A read costs about 1 ms per element here too, even as one request: 244 ms for 60 rows of 4 cells. The tree alone is 84 ms; each property adds 3–8 ms, except the legacy state, which adds 60. Asking for that only when Return is pressed, reading only visible rows between steps and not reading twice in a row took eight clicks around the table to about 1.1 s.
- [M] Letting steps name controls that aren't on screen yet didn't help here by itself: settings took 8 turns in 4 of 4 runs, 12.3 s on average. The model reopened tabs at the end to check what it had set, because the answer shows only the last tab.
- [M] **Reporting changed controls that are out of view again** (`after step 1: radiobutton "Dark" on`) brought that to 6 turns in 6 of 8 runs, 10.7 s on average; 8 turns in the other two. All 12 runs were right. Now in both versions; the Mac saw no time change.
- [M] Calculator: 28 ms a read, eight buttons in 379 ms.
- [M] Full link-time optimisation made the build take 8 min 20 s; without it, 43 s, and about 4 s for a rebuild. The exe is 1.1 MB.

- [M] Brought to the front by a `front` step, the app is there for 0.12 s before a following wait gives the front back. An app that asks for the front itself was never seen there (about 500 samples), so whether Windows refused it or it was put back at once isn't known.

## What UI Automation couldn't do

- [M] **It changes what classic controls show without telling their app.** Choosing in a pop-up and switching a tab looked right in the window and did nothing. The first form run answered "Team" on screen and "Free" in the saved record. An agent can't see this. We send the app the missing notification (pop-up, slider) or a background click (tab, list box). The slider's and list box's fixes went in without first seeing them fail [G]. Fixtures must record what the app was *told*, not what it shows.
- [M] **Pressing a classic button or checkbox brings its window to the front,** through UI Automation or by any posted message: the button focuses itself. Marking the window `WS_EX_NOACTIVATE` during the step stops it. If thirdhand is killed within that moment, the window keeps the mark until its app restarts [G]. Calculator doesn't do this.
- [M] Classic pop-ups call themselves writable, so they look like text fields. We go by whether there is a field inside.
- [M] Classic list rows are named after their first cell only. We join the cells.
- [M] Focusing a field takes the foreground, so a click on a field is only remembered until a key needs it.
- [G] Closed menus of modern apps don't show their shortcuts, so an unusual Ctrl+key in them can't be judged by what it does.
- [G] No way to ask which file a window shows. "Saved to" covers files opened through `look` or named on the app's command line.

## Where the contract didn't fit

Agreed with the Mac side: "this computer's" in the text; "app ID" for "bundle ID"; `ctrl+s` as the example, with `cmd` accepted as Control; the Windows key refused; the Delete key asked about outside text fields; agent apps blocked.

- An allow list for programs in the Windows folder, since it is full of ones that run code. Everything else there is off limits, running or not.
- Explorer shows only windows that are real folders. Control Panel pages and the Run dialog are Explorer windows too.
- A pipe can't be half closed: the agent leaving ends the connection.
- One app at a time may be brought to the front, across all agents, or they would give the wrong window back to the person.
- After an app comes forward, a key is judged again: only then do some apps say what has the focus.

## Freefall

Read at commit a85dec9 (MIT): `uia.rs`, `background.rs`, `win/ax.rs`, `win/input.rs`, `winlist.rs`, `win/probe.rs`. Ideas only, no code copied, so there is no `THIRD_PARTY.md`.

- **Took:** one cached request per window; time limits on UI Automation calls; what can't be asked counts as a password; one pattern chosen, never a chain of tries after a failure; the default action as the last resort; finding a Store app inside its frame; posting plain keys to the focused control; keeping one COM apartment for the life of the process.
- **Didn't fit:** finding a control again by its name and place (we keep its runtime ID, so refs last); refusing to press things that would focus; clipping values to 200 characters; pictures and voice.
- It has nothing about the two big ones above: controls that don't tell their app, and buttons that come forward.

## What I'd do differently

- Start with fixtures in each toolkit (classic, WinForms, WPF, WinUI, Chromium). Classic Win32 alone produced nearly every finding here.
- Check "never in front" from the first test. It was failing unnoticed while everything else passed.
- Check after each act that the app was told, where a control allows it, instead of a fix per control class.
- Share the instruction texts and word lists between the two versions as data. They are copied by hand now.

## Open

- Not mirrored from the Mac: web pages in Chrome. `bench/web` runs only on a Mac.
- [M] A control that goes out of view and comes back gets a new ref: "Dark" was e5, then e20 after a trip to another tab. Keeping the old one would let an agent reuse what it knows.
- Notepad: opening, editing, saving, menus in modern apps, and the Ctrl+S route that needs the front. Written, never run.
- The approval dialog, the stop key and `resume` with a real person.
- Would a shorter step format save seconds? [G] Output is most of the time in the contacts job.
- Lists that only build their visible rows (WPF, WinUI) will need scrolling to show the rest. [G]
- Apps run as administrator can't be read. [G]
- The word list and Explorer rules in languages other than English.
