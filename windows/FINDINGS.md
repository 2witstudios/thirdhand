# Findings (Windows prototype)

One Windows 11 PC, Claude Sonnet 5.6, 2026-12-25 and 26. **[M]** measured, **[G]** guessed. Tried only on our own test apps, Calculator and one web page of ours, so the numbers show progress, not standing against other tools.

## Timings

| Job, 3 runs each | Seconds | Turns | Right | Mac |
|---|---|---|---|---|
| Form | 6.9, 7.3, 7.4 | 4 | 3 of 3 | |
| Calculator, 1234 × 56 | 4.7, 4.9, 4.9 | 3 | 3 of 3 | |
| 4 of 60 look-alike orders | 8.0, 8.4, 8.8 | 3 | 3 of 3 | 10.0 s, 4 turns |
| Six settings over three tabs | 8.9, 13.5, 13.9 | 6–8 | 3 of 3 | 12.1 s, 6–8 turns |
| Six contacts, one refused | 16.2, 16.8, 18.0 | 5 | 3 of 3 | 18.1 s, 5 turns |
| Edit and save in Notepad | not run | | | |
| Store page in Chrome, 9 runs | 8.3–9.5 | 4 | 9 of 9 | 10.4–26.5 s, 5–8 turns |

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

## Web pages in Chrome

Chrome 159, a separate copy with an empty profile, behind another app. `bench/web/test.py` passes with the Mac's checks unchanged, and four more for Windows.

- [M] **A Chrome window that is completely covered shows no page.** Chrome stops drawing it, so its page never reaches UI Automation: 0 pages in 2.5 s, whatever we read (7 tries). Behind a maximised window that is the normal case. Chrome does draw covered windows while Windows shows its own previews, and it knows those by a window's class name. An invisible one-pixel window of ours with that name has the page there in about 0.1 s. Nothing of the person's moves. It goes away after 45 s without use. This leans on Chrome's insides and may stop working in a later version. While it shows, every covered Chrome window on the PC draws, which costs some power [G].
- [M] **Waking the page needs nothing else.** Reading the window is enough. First look 220–250 ms, 0.4–0.7 s with three Chromes at once (Mac: 2.3 s). Later looks 25–35 ms for 39 lines, controls out of view included. It stayed on throughout a run; we never turn it off.
- [M] **A minimised window takes what is done to it and shows none of it.** The text reached the page and the read said it hadn't. We put the window back, behind all others, and leave it there. It came forward for 0.01 s. A maximised window comes back at its normal size [G].
- [M] **A rich text box shows a value it is given and doesn't tell its page,** as on the Mac. Typing does tell it. Characters posted to Chrome's window arrive as trusted input from behind, emoji too, so the Mac's detour for those isn't needed. About 1 ms a character: 993 characters took 0.9 s. Shift goes with a new line, since plain Return sends in many boxes.
- [M] **How the focus is set decides whether Chrome jumps forward.** UI Automation's own `SetFocus` brought it to the front. The older `IAccessible` "take focus", with the window marked `WS_EX_NOACTIVATE`, never did.
- [M] So plain keys (Return, Tab, Backspace) work in a page's field without the front too. Keys with Ctrl, Shift or Alt still need it.
- [M] **A page's drop-down closes again within moments if the page hasn't got the focus.** With three Chromes busy, `choose` failed in 6 of 18 tries. Giving the control the focus first, still from behind: 0 of 60, and faster. Two earlier guesses were wrong: that the Chromes close each other's lists, and that our second press did it. Letting them take turns only cost time.
- [M] Text fields, checkboxes, radio buttons, buttons out of view and page-drawn lists all worked and told their page with no special handling. Such lists have real options here, not plain text. Each act took 0.1–0.4 s, or 0.8–0.9 s when it had to wait for the page or nothing visible changed.
- [M] The job says "build 42" and the option is "Build 42". `choose` failed once in each of 6 model runs before a word was enough, and in none of 9 since: always 4 turns instead of 4–5.
- [M] 30 quick choices, each checked by a separate look and the page's record: 30 right, 0.23 s each. In our own classic app: 30 right, 0.35 s each, and 10 plans of three choices in a row were right too.
- [M] The first six model runs were right too: 7.9–18.6 s, 4–8 turns.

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

## Hosted machines

GitHub's hosted Windows machines run real apps: they have a desktop somebody is signed in to, 1024 × 768. `.github/workflows/windows.yml` builds once and runs four suites side by side on Windows Server 2025 (x64) and Windows 11 (ARM), in about 5½ minutes. Both are free for a public repository. Nothing that opens a window has to run on a person's PC any more.

- [M] **A new machine needs its desktop cleared.** Windows 11 covers it with first-run privacy questions, and then opens the Start menu by itself. Every check about the front was wrong until both were gone.
- [M] **Until somebody presses a key or clicks, any app may come forward.** On the Server machine Chrome came forward for up to 0.15 s whenever a control in its page got the focus, in 12 of 12 runs. After one key press or click: 0 of 20, also after moving the mouse or opening another app. Every PC in use has had one, so the workflow presses Shift once. A PC signed in automatically and never touched would show it.
- [M] Notepad ran on both, the classic one and Windows 11's. The latter refused a file the way we handed it over, so apps that do are now given its path instead. In front for at most 0.18 s to save.
- **What can't run there:**
  - Allow, the stop key and `resume`, which are for a person to answer. The refusals are tested.
  - `bench/goal.py` and `bench/web/goal.py`: they need a paid model and its key.
  - Calculator on the Server machine, which has none. No suite uses it, only a model job.
  - Windows 11 on x64: GitHub offers it free only on ARM.
  - More than one screen, other scalings, and an app run by another user.

## Someone typing meanwhile

On the Mac, an open menu took the person's keyboard and their keys landed in the agent's form (6 of 6). `bench/typing.py` has a witness type in the window in front while an agent works behind it.

- [M] **Windows doesn't have that problem.** On both machines, 5 runs of each: typing with pauses, without a pause, with a pop-up clicked, and while a page in Chrome is filled in, twice. Every form was right and every key arrived, 50 of 50. That was so on the Server machine before anything was changed, with a clicked pop-up still open.
- A clicked pop-up is read and closed again anyway, as on the Mac: left open, its list lay over the person's window until someone closed it. The answer names what it offers.

## Two copies side by side

- [M] All copies used to share one pipe per user, so building or testing one would have ended another that agents were using, and sent those agents to a test copy that refuses everything. Each program file now has its own pipe. A copy elsewhere answered 152 of 152 looks while the whole suite ran. The stop file is still shared, so stopping one stops all; the suite's own stop check does that too, for a moment.
- [M] Quitting could hang for good, one processor core busy (seen once, over 6 minutes). Windows' ordinary exit first cuts off the other threads. It now ends at once.

## What I'd do differently

- Start with fixtures in each toolkit (classic, WinForms, WPF, WinUI, Chromium). Classic Win32 alone produced nearly every finding here.
- Check "never in front" from the first test. It was failing unnoticed while everything else passed.
- Check after each act that the app was told, where a control allows it, instead of a fix per control class.
- Share the instruction texts and word lists between the two versions as data. They are copied by hand now.

## Open

- Chrome: real sites, frames, file uploads, editors that keep their own copy of the text, Edge and Electron apps (built on the same thing, untried).
- [M] A control that goes out of view and comes back gets a new ref: "Dark" was e5, then e20 after a trip to another tab. Keeping the old one would let an agent reuse what it knows.
- Notepad on a person's PC. Opening, editing and saving pass on hosted machines.
- The approval dialog, the stop key and `resume` with a real person.
- Would a shorter step format save seconds? [G] Output is most of the time in the contacts job.
- Lists that only build their visible rows (WPF, WinUI) will need scrolling to show the rest. [G]
- Apps run as administrator can't be read. [G]
- The word list and Explorer rules in languages other than English.
