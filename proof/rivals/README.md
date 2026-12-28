# thirdhand and its rivals, without a model

Ten jobs over our own test apps (`proof/apps`), written down on 2026-12-27, before any of the tools was installed or run. The jobs don't change after the first result. If one has to, this page says so, and why.

**How to read the numbers.** A job counts as right only if it was right in the end and *clean*. Not clean is every run in which something the person typed or clicked was in the app, even for a moment and put right later, or in which a key or click of theirs never reached their own window, wherever it went. If only an open list took it, nobody can know: no app's record has the keys pressed in a list. Those runs have a column of their own and are never counted as clean. The rule is the same for every tool, ours too, and one function decides it (`state` in `jobs.py`).

We got this wrong three times on 2026-12-27, before anybody else had used the numbers. First we said that keys which had been typed into the form and taken out again had done nothing. Then we called runs clean in which the person's clicks were in the app. Then we did so where a key had gone to an open list. `clean.py check` has a made-up record for each of the three, and all published runs were counted again.

**Every number in the part about the runs, from "Before you read the tables" to "What comes next", is written by `table.py` from the records in `results/`,** and a check fails if one differs or was typed by hand there. The few outside it are typed, each with a link to its run.

## The jobs

Each begins with the app open behind the person's windows and in its first state. The steps are known beforehand, so no model is needed and nothing is guessed: a tool gets the labels a person would read, and finds the controls itself.

| | Job | On the Mac | On Windows | Right when the app's own record has |
|---|---|---|---|---|
| 1 | Fill in the form (two fields, a pop-up, a checkbox) and save | AppKit | WinForms | `saved` with exactly these values |
| 2 | The same | SwiftUI | WPF | the same |
| 3 | The same | Electron | Electron | the same |
| 4 | The same | page in Chrome | page in Chrome | the same |
| 5 | Choose "Parcel 1150" in a list of 200, far out of view | AppKit | WinUI | `selected` "Parcel 1150" |
| 6 | Actions > Refresh in the menu bar | SwiftUI | Win32 | `menu` "Actions > Refresh" |
| 7 | Press Check, and report the answer, which comes 0.8 s later | page in Chrome | page in Chrome | `answered`, and the tool's own output has "All is well" |
| 8 | Rename in a dialog: open it, type, confirm | Electron | Electron | `renamed` with the new name |
| 9 | Open the file picker and cancel it | AppKit | WPF | `attached` with nothing |
| 10 | Three forms one after another, each with its own values and saved | AppKit | WinForms | three `saved`, in order, each exact |

They were chosen to cover each thing the test apps have, and each toolkit at least once, one simple job each and one long one. Left out: "Delete everything", because asking the person is our own rule and no fault in a tool that has none.

**An eleventh, added after the first results, on the Mac only:** choose a radio that a page builds itself. We had found that our new hands press it and nothing happens, 0 of 30 times ([run 52186480206](https://github.com/2witstudios/thirdhand/actions/runs/52186480206)), and wanted to know whether the others manage. So it was picked knowing that we may lose it, and isn't counted among the ten. The page is `proof/apps/web/own.html`, with a radio built as Chrome's own settings build theirs; right is `chosen` "Own two". Each tool first acts on the control by its name. If nothing changed, it takes the next way its guide has, and the raw file says which one did it. A click at a point gets that point from the page, as one who sees the window would.

## What is noted

For each job and tool, five runs, with the simulated person (`proof/witness`) at work in front. It is another person in each run, numbered 1 to 5, and the same five for every tool. They pause for a second about as often as people do who write or copy a text, but they are more alike than people are (`FINDINGS.md`). Noted are:

- **right in the end**, by the app's record as it is when the person's round is over, after the same wait for every tool. What counts is what the app has then: the same form saved twice is as right as saved once. That it was saved again is told with the runs that weren't clean. Until 2026-12-28 we looked just after the answer and wanted exactly one save, so that the same end counted as right or as wrong by a few milliseconds. `came_out` in `jobs.py` decides it now, for all the old records too;
- **not known whose doing**: a right result that a key or click of the person's may have brought about, and not the tool. It counts as that if Space, Return, a click, or the first letter of what was chosen never reached their own window and came at most 50 ms before the item was chosen, the form saved, or its choice or checkbox last set. Those aren't counted as right, for any tool. It was the tool all the same if the last key or click that the app logged before that came after the person's and isn't theirs. In these runs twice that time gives the same tables, but for one of the Mac's runs that are taken out: there a form was saved 57 ms after their Space. The other way round nothing is taken off: a result that the person's key spoiled is wrong, because it was the tool that had put its app in front. How much that typing decides: Cua Driver, allowed the front, had 6, 7 and 8 of its 10 jobs on Windows right in three runs with the same route ([52217694322](https://github.com/2witstudios/thirdhand/actions/runs/52217694322), [52215373721](https://github.com/2witstudios/thirdhand/actions/runs/52215373721) and [52223736696](https://github.com/2witstudios/thirdhand/actions/runs/52223736696), a trial that is in no table). So a difference of two means nothing there. Our own first records on the Mac have no clock of the person's and no names of the keys a list took. There every such key counts, whenever it came. So our own are judged more strictly than the others there, because those records can't rule it out;
- **and clean**, as said above, of the right ones. A form's values are held against that form's own, also where three are filled in one after the other. What a tool does wrong by itself, while the person loses nothing, isn't counted against clean. One thing can't be seen: a key that happened to be the next letter of what the tool wrote;
- **at the first try**, from the Mac's five runs on: how many were right without a second one, with its own time and calls. The first try ends where an answer says no and the route goes on all the same: it looks again, tries again, or takes the next way in the guide. That way a tool that leaves the waiting to its agent can be seen, ours too. A tool whose guide has it look before it acts does both in one try;
- **time**, from the first call to the last answer;
- **calls**, and **characters returned**: what an agent would wait for and read;
- **questions to the person** that a tool wanted to ask, counted over all the runs of a job. Nobody is there to answer, so each is refused, and a job that needed one fails. A tool that instead tells its agent to get the person's leave first has declined the job, and is marked "not for this" as below;
- **what the person lost**: keys, clicks, the front, a window over theirs, the pointer, the clipboard, as the witness reports it.

A tool that can't do a job by design is marked "not for this", with the line of its documentation that says so. That isn't a wrong answer. A job a tool's documentation says it does, and that fails, is wrong.

## The tools

Each is the newest version on the day of the run, set up as its makers' documentation says, word for word in `setup/`, with what it sends to its makers turned off where it allows that. Each does a job by the fastest route its own documentation recommends, several steps in one call where it can. If a tool's answer or its guide says to look again or to try again, it gets that, up to four tries, the same for all, and each counts as calls and time.

**Where rivals looked worse through our fault.** Until 2026-12-28 our routes left out ways on that the rivals' own answers name. So we had called agent-desktop and Cua Driver wrong in "far down a list" on the Mac, and agent-desktop "not for this" in the page's forms, the WPF form and the menu bar on Windows, without having tried what they said to do. We then read every failed or declined answer of theirs, and put in what they say:

- agent-desktop, where a row is off the screen: scroll to it, look afresh, try again. Where a choice fails: look at the state, write the value, or act on the option itself in a fresh look. Where a control doesn't do what was wanted: use an action it advertises;
- Cua Driver, where a row can't be targeted: scroll and click at its place in a picture of the window. Where a menu isn't found: read the titles and try again. Where it stopped typing halfway: write the field again, which replaces all of it. Where it couldn't give the front back: look, and do what isn't done yet.

Two more faults of ours were in how a run began, and made rivals look as if they cost the person more than they do. Our own two on the Mac ran before both were mended:

- Each tool's server went on from one run to the next. Cua Driver's own pointer stays where it was until its next call, so it lay over the person's windows when the next run began, and we counted it there. Now every tool's server is started anew for each run, before the person begins, and its start isn't in the time. The first call after it is, for every tool alike, and what is slow only once is in every run's time now;
- Playwright's browser was opened while the person was already at work, though every other tool gets its app opened before. On the Mac that took the front and didn't give it back, and we counted every key lost to it. Now it is opened before the person begins. Whoever uses it with a browser that is seen will meet this once, when it opens.

The last was in our route for Cua Driver with the front allowed, on the Mac. It gave the app the front only once, though the tool's answer asks for it each time. We mended that, so that it is given up to three times. But our route never gives the front back, and we found no call for that in its documentation, which says that `bring_to_front` leaves the app in front. So what this costs the person says more about our route than about the tool, and we took these runs out of the Mac's tables. What they were is said there.

All the rivals' runs were then made again, and the new ones replace all the earlier ones, whether better or worse.

Our own two tools' failed answers were read in the same way. They name no way on that our routes leave out now. The first run on the Mac, where a page was still loading or the person was busy, was from before our routes followed that.

**The order of the tools is fixed, ours first.** Whatever is cold on a machine is paid by the first one. That can only cost us, and shows in the longest time more than in the median.

- **thirdhand, new**: the server, the engine and the system's hands from `crates`, which are what we release, as an MCP server of its own (`new/`). Its caller has the person's full trust and may use every app and website, so that it needn't ask, as the others don't. The process that stays, which the release has, isn't part of it: here everything ends with the agent. It isn't the released app, because nobody could answer that one on a hosted machine. It asks the person about every caller it doesn't know, so far it knows none, and its window takes only clicks and keys that macOS says came from a device (`by_hand` in `crates/mac/src/question/panel.rs`). The window on Windows takes no clicks that a program made either. There one switch is on that the release doesn't have on (`made_up_clicks_are_theirs`): the simulated person's clicks are made by a program, and have to count as a person's.
- **thirdhand, prototype**, the one before that, in Swift for the Mac and in Rust for Windows.
- **Cua Driver** and **agent-desktop**, which both work on Mac and Windows.
- **Playwright MCP**, for jobs 4 and 7: the browser tool with the most downloads on npm in the month before (49 million; Chrome DevTools MCP 14, agent-browser 13).

Nothing of ours is in their environment, and they run only on GitHub's hosted machines.

**How each is started on the Mac.** Their makers have an MCP server started by the agent's program, which itself is an app in use or runs in one, such as Terminal. So the whole comparison runs as one job that launchd starts in the way it starts such an app (`proof/as-an-app.sh`, `ProcessType` `Interactive`), and the comparison starts every tool from there, as an agent would, and the simulated person too. The one exception is the prototype's own app, which macOS starts, as on a person's Mac. Each run first measures how late its waits end in each of these ways, and stops if one is more than 10 ms late in the middle (`proof/waits.py`). The runs from before this are named below.

<!-- runs -->
**Before you read the tables.** Everything is from GitHub's hosted machines, with a simulated person. On Windows every tool did five runs of each job, on one commit. On the Mac it did each job once, all with person 1, and not all tools ran at the same time: our own two are from [run 52196499075](https://github.com/2witstudios/thirdhand/actions/runs/52196499075), commit `77727be5`, and the rivals' are newer. So ours are from before the mends to our hands that these runs led to, and also from before a tool's server was started anew for each run and a browser was opened before the person began. One run of a job shows what can happen. It is no ranking of anybody.

## Mac, before the mends

This isn't the Mac's table. That will be five runs of each job, on one commit, after the mends to our Mac hands that these runs led to.

**Each job once, all with person 1.** Ours are from [run 52196499075](https://github.com/2witstudios/thirdhand/actions/runs/52196499075), commit `77727be5`. The rivals' are from [run 52217818753](https://github.com/2witstudios/thirdhand/actions/runs/52217818753), with our faults named above put right. The radio is among the jobs.

<!-- table.py tools mac-52196499075.jsonl mac-52217818753.jsonl -->

| Tool | Jobs | Right in the end | And clean | Not known if clean | Not known whose doing | Not for this | Wrong | Keys the person lost | Of those, to an open list | Downs and ups of the mouse lost | The front was away, and how often | The app's window over theirs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| thirdhand, new | 11 | 5 | 5 | 0 | 1 | 0 | form, native; form, newer native; form, Electron; form, page; radio of its own | 1 | 1 | 0 | 0.7 s, 5× | 1.3 s, 6× |
| thirdhand, prototype | 11 | 5 | 5 | 0 | 2 | 0 | form, newer native; form, Electron; a dialog; radio of its own | 2 | 2 | 0 | never | 1.0 s, 3× |
| Cua Driver | 11 | 8 | 7 | 0 | 0 | 3 | - | 0 | 0 | 2 | 1.0 s, 1× | 1.7 s, 4× |
| agent-desktop | 11 | 2 | 2 | 0 | 0 | 5 | form, Electron; form, page; far down a list; radio of its own | 0 | 0 | 0 | never | never |
| Playwright MCP | 3 | 3 | 3 | 0 | 0 | 0 | - | 0 | 0 | 0 | never | never |
| Playwright MCP, --headless | 3 | 3 | 3 | 0 | 0 | 0 | - | 0 | 0 | 0 | never | never |

<!-- end -->

Cua Driver had more jobs right than either of ours. The last columns are sums over all of a tool's jobs, right and wrong, from the start of its app to the end. The down and the up of a mouse button are counted each. Cua Driver's own pointer, which it draws over the screen, is left out.

**Cua Driver, allowed the front, isn't in these tables.** It got most of these jobs right, among them forms it declines without the front. But our route gives the app the front and never gives it back, so the person's keys go on into it. In the first of these runs the route did so a single time, and in the second as often as the answer asked. That mend made it look worse, not better: it lost the person more keys, and its three forms went from "not for this" to wrong:

<!-- table.py taken out mac-52217818753.jsonl mac-52221191849.jsonl -->

| Records | Commit | Jobs | Right in the end | And clean | Not known if clean | Not known whose doing | The front was away, and how often | Keys the person lost |
|---|---|---|---|---|---|---|---|---|
| `mac-52217818753.jsonl` | cbef7cfb | 5 | 4 | 1 | 0 | 0 | 17.2 s, 4× | 82 |
| `mac-52221191849.jsonl` | fcfc66b0 | 5 | 4 | 1 | 0 | 0 | 36.8 s, 5× | 168 |

<!-- end -->

Right, and not clean, or not known if clean or whose doing:

<!-- table.py not clean mac-52196499075.jsonl mac-52217818753.jsonl -->

- form, native, thirdhand, prototype, person 1: not known whose doing. Plan was set perhaps by a key that a list took; an open list took 1 key
- three forms, thirdhand, new, person 1: not known whose doing. Plan was set perhaps by a key that a list took; an open list took 1 key
- three forms, thirdhand, prototype, person 1: not known whose doing, and not clean. Plan was set perhaps by a key that a list took; an open list took 1 key; something of theirs in Email
- radio of its own, Cua Driver, person 1: not clean. 2 of the mouse (down or up) missing

<!-- end -->

Wrong, with what the tool said last and what the app has:

<!-- table.py wrong mac-52196499075.jsonl mac-52217818753.jsonl -->

- form, native, thirdhand, new, person 1: 1. FAILED: choose "Plan". The app doesn't answer. Nothing was saved
- form, newer native, thirdhand, new, person 1: 3. FAILED: choose "Plan". No control has that label. Nothing was saved
- form, newer native, thirdhand, prototype, person 1: step 3 (choose "Plan") failed: no control labelled "Plan". Nothing was saved
- form, Electron, thirdhand, new, person 1: 3. FAILED: choose "Plan". this list can't be read without opening it over the person's work. Nothing was saved
- form, Electron, thirdhand, prototype, person 1: step 1 (type "Full name") failed: no control labelled "Full name". Nothing was saved
- form, Electron, agent-desktop, person 1: set-value ERROR: Post-action state does not match the requested change. Nothing was saved
- form, page, thirdhand, new, person 1: 3. FAILED: choose "Plan". this list can't be read without opening it over the person's work. Nothing was saved
- form, page, agent-desktop, person 1: set-value ERROR: Post-action state does not match the requested change. Nothing was saved
- far down a list, agent-desktop, person 1: click ERROR: Target is not actionable: visible (live offscreen state is true). In the app nothing came of it
- a dialog, thirdhand, prototype, person 1: step 1 (click "Rename…") failed: no control labelled "Rename…". In the app nothing came of it
- radio of its own, thirdhand, new, person 1: 1. FAILED: click "Own two". It was done, and didn't come out as asked. It didn't change. In the app nothing came of it
- radio of its own, thirdhand, prototype, person 1: its last answer has no error: “ok, 1 step. Nothing visible changed. Window now:”. In the app nothing came of it
- radio of its own, agent-desktop, person 1: its last answer has no error: “mouse-click: ok”. In the app nothing came of it

<!-- end -->

Each tool's version and records:

<!-- table.py made on mac-52196499075.jsonl mac-52217818753.jsonl -->

| Tool | Version | Records | Commit |
|---|---|---|---|
| thirdhand, prototype | the prototype | `mac-52196499075.jsonl` | not noted |
| thirdhand, new | 0.2.0 | `mac-52196499075.jsonl` | not noted |
| Cua Driver | 0.86.0 | `mac-52217818753.jsonl` | cbef7cfb |
| agent-desktop | 1.4.1 | `mac-52217818753.jsonl` | cbef7cfb |
| Playwright MCP | 1.67.0-alpha-2026-12-17 | `mac-52217818753.jsonl` | cbef7cfb |
| Playwright MCP, --headless | 1.67.0-alpha-2026-12-17 | `mac-52217818753.jsonl` | cbef7cfb |

<!-- end -->

**The times of these runs aren't for comparing.** In run 52196499075 the waits of all but the prototype ended late: macOS does that to whatever a hosted machine's runner starts itself ([run 52198694842](https://github.com/2witstudios/thirdhand/actions/runs/52198694842)). From run 52202600637 on everything is started as an app in use, and `proof/waits.py` measures it before each run.

**The runs before that** are in `results/mac-52188264448.jsonl` and `results/mac-52191848609.jsonl`, and nothing here is made from the rivals' part of them: our routes were wrong for them in more ways than one.

**After the first mends, four jobs again, five times each** ([run 52202600637](https://github.com/2witstudios/thirdhand/actions/runs/52202600637), pull request #123 at `4b66826`). Only our two ran, on one machine. The mends were a longer wait for a page that is loading, and opening an app's list in a short pause if no whole one comes.

<!-- table.py lists mac-52202600637.jsonl -->

| Job | Tool | Right in the end | And clean | Not known if clean | Not known whose doing | Time, median (longest) | Openings seen | Keys lost, all | For each opening | Runs with something of theirs in a field | Times it had the front |
|---|---|---|---|---|---|---|---|---|---|---|---|
| form, native | thirdhand, new | 3 of 5 | 3 | 0 | 2 | 5.4 (6.5) s | 6 | 3 | 0.50 | 1 | 6 |
| form, native | thirdhand, prototype | 4 of 5 | 4 | 0 | 1 | 7.1 (11.8) s | 5 | 1 | 0.20 | 0 | 0 |
| form, page | thirdhand, new | 0 of 5 | 0 | 0 | 0 | 2.4 (2.5) s | 0 | 0 | - | 0 | 0 |
| form, page | thirdhand, prototype | 5 of 5 | 5 | 0 | 0 | 3.0 (3.3) s | 0 | 0 | - | 0 | 0 |
| a late answer | thirdhand, new | 5 of 5 | 5 | 0 | 0 | 3.1 (3.1) s | 0 | 0 | - | 0 | 0 |
| a late answer | thirdhand, prototype | 5 of 5 | 5 | 0 | 0 | 3.5 (3.5) s | 0 | 0 | - | 0 | 0 |
| three forms | thirdhand, new | 3 of 5 | 3 | 0 | 2 | 14.6 (19.9) s | 18 | 4 | 0.22 | 2 | 18 |
| three forms | thirdhand, prototype | 5 of 5 | 5 | 0 | 0 | 9.4 (14.1) s | 5 | 0 | 0.00 | 0 | 0 |
| both native ones | thirdhand, prototype | 9 of 10 | 9 | 0 | 1 | 8.2 (14.1) s | 10 | 1 | 0.10 | 0 | 0 |
| both native ones | thirdhand, new | 6 of 10 | 6 | 0 | 4 | 8.7 (19.9) s | 24 | 7 | 0.29 | 3 | 24 |

<!-- end -->

<!-- table.py not clean mac-52202600637.jsonl -->

- form, native, thirdhand, new, person 1: not known whose doing. Plan was set perhaps by a key that a list took; an open list took 1 key
- form, native, thirdhand, new, person 3: not known whose doing, and not clean. Plan was set perhaps by a key that a list took; an open list took 2 keys; something of theirs in Email
- form, native, thirdhand, prototype, person 1: not known whose doing. Plan was set perhaps by a key that a list took; an open list took 1 key
- three forms, thirdhand, new, person 1: not known whose doing, and not clean. Plan was set perhaps by a key that a list took; an open list took 2 keys; something of theirs in Email
- three forms, thirdhand, new, person 3: not known whose doing, and not clean. Plan was set perhaps by a key that a list took; 1 key missing; an open list took 1 key; something of theirs in Email

<!-- end -->

The new one can't choose in a page's own list yet. In the native jobs it costs the person more keys for each opening than the prototype, and more than the limit we set. While its app had the front, the person's next keys were typed into Email, the field that was written last. It put the field right just before it pressed Save, so what was saved was what the job asked for each time, and it didn't tell the agent. That must not happen at all, however seldom, and is to be mended.

**"The app doesn't answer."** counts as a failure of the new thirdhand like any other. How often the native form ended so, over all its runs so far:

<!-- table.py no answer all mac-52191848609.jsonl mac-52196499075.jsonl mac-52206849181.jsonl mac-52207889471.jsonl mac-52202600637.jsonl -->

| Records | Commit | Single native forms | Of those, ended so |
|---|---|---|---|
| `mac-52191848609.jsonl` | not noted | 1 | 0 |
| `mac-52196499075.jsonl` | not noted | 1 | 1 |
| `mac-52206849181.jsonl` | 3aae6352 | 3 | 0 |
| `mac-52207889471.jsonl` | 053c47c4 | 4 | 3 |
| `mac-52202600637.jsonl` | not noted | 5 | 0 |
| all | | 14 | 4 |

<!-- end -->

One of those in `mac-52207889471.jsonl` had a fault put into it on purpose, a key of the person's in Email, which has nothing to do with this. The words are wrong: the app does answer, and our own time runs out. [Run 52210174424](https://github.com/2witstudios/thirdhand/actions/runs/52210174424), the Mac lane's, has the only failure with a trace: half the time went by until the app was in front, the rest on reading the window, and the list was never opened. Ours had no trace. In run 52196499075 the witness saw the list open for a moment before the time was up, so there it got further than that; in the others not made with a planted fault it saw no list.

**What is left out of these files.** Our check for personal data takes a made-up address that isn't quite the known one for somebody's. So the app's note of the moment when the address in Email was typed all but its last letter is left out, and where a letter of the person's had got into it, the files say that in words.

## Windows, 2026-12-28

Hosted Windows Server 2025, [run 52217694322](https://github.com/2witstudios/thirdhand/actions/runs/52217694322): five runs of each job, one machine for each job with all the tools on it. Times compare within a job, not between jobs. These runs replace all of those from the day before, for every tool.

<!-- table.py tools windows.jsonl -->

| Tool | Jobs | Right in the end | And clean | Not known if clean | Not known whose doing | Not for this | Wrong | Keys the person lost | Of those, to an open list | Downs and ups of the mouse lost | The front was away, and how often | The app's window over theirs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| thirdhand, prototype | 50 | 45 | 45 | 0 | 0 | 0 | far down a list (5×) | 0 | 0 | 0 | never | never |
| Cua Driver | 50 | 35 | 35 | 0 | 1 | 0 | form, Electron (5×); form, page (5×); menu bar (4×) | 275 | 0 | 14 | 53.7 s, 9× | 13.5 s, 6× |
| Cua Driver, allowed the front | 10 | 6 | 0 | 0 | 0 | 0 | form, Electron; form, page (3×) | 608 | 0 | 42 | 126.0 s, 15× | 13.5 s, 35× |
| agent-desktop | 50 | 30 | 30 | 0 | 0 | 20 | - | 0 | 0 | 0 | never | never |
| Playwright MCP | 10 | 10 | 10 | 0 | 0 | 0 | - | 0 | 0 | 0 | never | never |
| Playwright MCP, --headless | 10 | 10 | 10 | 0 | 0 | 0 | - | 0 | 0 | 0 | never | never |

<!-- end -->

"Not for this" is a job that a tool declines by design. "Its own pointer" is the second pointer Cua Driver draws on the screen as it works. It is on as the tool comes, and it can be switched off. It takes no key or click, so it is counted apart.

**What the tools say of their own steps.** Many controls show what they were given without saying whether their app heard of it. thirdhand, Cua Driver and agent-desktop tell the agent so, step by step and each in its own words: thirdhand "SENT, NOT CONFIRMED", Cua Driver "effect not verified", agent-desktop "delivered_unverified". An agent that reads it has to look again. Counted by one rule: every step that the tool says it did, and how many of those it says it isn't sure of. When a tool calls a step sure is its own measure, so these shares say how often an agent has to look again, and not how good a tool is.

The new thirdhand isn't in this page's other tables for Windows yet. Its only records there are from a trial, each job once ([run 52231810797](https://github.com/2witstudios/thirdhand/actions/runs/52231810797)). The Mac's are the runs that the Mac's tables have.

<!-- table.py sure windows.jsonl / windows-52231810797.jsonl / mac-52196499075.jsonl mac-52217818753.jsonl / mac-52202600637.jsonl -->

| System | Tool | Records | Steps it says it did | Of those, it said it wasn't sure | Share | Of those, in a job that came out right |
|---|---|---|---|---|---|---|
| Windows | thirdhand, new | `windows-52231810797.jsonl` | 43 | 43 | 100% | 43 |
| Windows | Cua Driver | `windows.jsonl` | 226 | 166 | 73% | 100 |
| Windows | Cua Driver, allowed the front | `windows.jsonl` | 28 | 28 | 100% | 21 |
| Windows | agent-desktop | `windows.jsonl` | 165 | 60 | 36% | 60 |
| macOS | thirdhand, new | `mac-52196499075.jsonl`, `mac-52202600637.jsonl` | 146 | 100 | 68% | 49 |
| macOS | Cua Driver | `mac-52217818753.jsonl` | 23 | 11 | 48% | 11 |
| macOS | agent-desktop | `mac-52217818753.jsonl` | 13 | 2 | 15% | 1 |

<!-- end -->

<!-- table.py jobs windows.jsonl -->

| Job | Tool | Right at the first try | Its time, median (longest), and calls | Right in the end | And clean | Not known if clean | Not known whose doing | Time, median (longest) | Calls | Characters | Wanted to ask | The person lost, in how many runs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| form, native | thirdhand, prototype | 5 of 5 | 1159 (1271) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1159 (1271) ms | 1 | 252 | 0 | nothing |
| form, native | Cua Driver | 5 of 5 | 1958 (1983) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1958 (1983) ms | 1 | 1407 | 0 | its own pointer drawn over the screen: 2 |
| form, native | agent-desktop | 5 of 5 | 4671 (5550) ms, 2 | 5 of 5 | 5 | 0 | 0 | 4671 (5550) ms | 2 | 5111 | 0 | nothing |
| form, newer native | thirdhand, prototype | 5 of 5 | 1103 (1272) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1103 (1272) ms | 1 | 930 | 0 | nothing |
| form, newer native | Cua Driver | 5 of 5 | 1288 (1351) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1288 (1351) ms | 1 | 1440 | 0 | its own pointer drawn over the screen: 2 |
| form, newer native | agent-desktop | 0 of 5 | 3580 (4316) ms, 2 | not for this | - | - | - | 4569 (5464) ms | 5 | 16783 | 0 | nothing |
| form, Electron | thirdhand, prototype | 5 of 5 | 737 (751) ms, 1 | 5 of 5 | 5 | 0 | 0 | 737 (751) ms | 1 | 242 | 0 | nothing |
| form, Electron | Cua Driver | 0 of 5 | 1301 (1317) ms, 1 | 0 of 5 | 0 | 0 | 0 | 2352 (2393) ms | 2 | 2557 | 0 | its own pointer drawn over the screen: 1 |
| form, Electron | Cua Driver, allowed the front | 0 of 5 | 1869 (1887) ms, 1 | 4 of 5 | 0 | 0 | 0 | 2885 (3092) ms | 4 | 21819 and a picture | 0 | the front: 5, a window over theirs: 5, its own pointer drawn over the screen: 5, keys: 5, clicks: 3 |
| form, Electron | agent-desktop | 0 of 5 | 3115 (4149) ms, 2 | not for this | - | - | - | 4646 (6158) ms | 5 | 94160 | 0 | nothing |
| form, page | thirdhand, prototype | 5 of 5 | 941 (1005) ms, 1 | 5 of 5 | 5 | 0 | 0 | 941 (1005) ms | 1 | 251 | 0 | nothing |
| form, page | Cua Driver | 0 of 5 | 1774 (1784) ms, 1 | 0 of 5 | 0 | 0 | 0 | 3210 (3230) ms | 2 | 2283 | 0 | nothing |
| form, page | Cua Driver, allowed the front | 0 of 5 | 2282 (3022) ms, 1 | 2 of 5 | 0 | 0 | 0 | 3762 (4711) ms | 4 | 22590 and a picture | 0 | the front: 5, a window over theirs: 5, its own pointer drawn over the screen: 5, clicks: 5, keys: 5, the order of their windows: 5 |
| form, page | agent-desktop | 0 of 5 | 3213 (3288) ms, 1 | not for this | - | - | - | 12971 (13012) ms | 6 | 131018 | 0 | nothing |
| form, page | Playwright MCP | 5 of 5 | 1181 (1241) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1181 (1241) ms | 1 | 347 | 0 | nothing |
| form, page | Playwright MCP, --headless | 5 of 5 | 1156 (1175) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1156 (1175) ms | 1 | 347 | 0 | nothing |
| far down a list | thirdhand, prototype | 0 of 5 | 930 (973) ms, 1 | 0 of 5 | 0 | 0 | 0 | 930 (973) ms | 1 | 1425 | 0 | nothing |
| far down a list | Cua Driver | 5 of 5 | 8809 (9060) ms, 1 | 5 of 5 | 5 | 0 | 0 | 8809 (9060) ms | 1 | 4416 | 0 | nothing |
| far down a list | agent-desktop | 5 of 5 | 1631 (1727) ms, 4 | 5 of 5 | 5 | 0 | 0 | 1631 (1727) ms | 4 | 3207 | 0 | nothing |
| menu bar | thirdhand, prototype | 5 of 5 | 1141 (1242) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1141 (1242) ms | 1 | 37 | 0 | nothing |
| menu bar | Cua Driver | 0 of 5 | 1919 (1926) ms, 2 | 0 of 5 | 0 | 0 | 1 | 5604 (6111) ms | 5 | 18492 and a picture | 0 | the front: 5, a window over theirs: 5, keys: 5, a menu open: 5, its own pointer drawn over the screen: 5, clicks: 4, the order of their windows: 1, the pointer: 1 |
| menu bar | agent-desktop | 0 of 5 | 339 (365) ms, 2 | not for this | - | - | - | 868 (922) ms | 4 | 46388 | 0 | nothing |
| a late answer | thirdhand, prototype | 5 of 5 | 1236 (1549) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1236 (1549) ms | 1 | 91 | 0 | nothing |
| a late answer | Cua Driver | 5 of 5 | 1483 (1488) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1483 (1488) ms | 1 | 1082 | 0 | its own pointer drawn over the screen: 2 |
| a late answer | agent-desktop | 0 of 5 | 412 (3716) ms, 1 | 5 of 5 | 5 | 0 | 0 | 2823 (11272) ms | 3 | 2761 | 0 | nothing |
| a late answer | Playwright MCP | 5 of 5 | 1879 (2376) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1879 (2376) ms | 1 | 235 | 0 | nothing |
| a late answer | Playwright MCP, --headless | 5 of 5 | 2346 (2375) ms, 1 | 5 of 5 | 5 | 0 | 0 | 2346 (2375) ms | 1 | 235 | 0 | nothing |
| a dialog | thirdhand, prototype | 5 of 5 | 563 (627) ms, 1 | 5 of 5 | 5 | 0 | 0 | 563 (627) ms | 1 | 185 | 0 | nothing |
| a dialog | Cua Driver | 0 of 5 | 447 (455) ms, 1 | 5 of 5 | 5 | 0 | 0 | 942 (950) ms | 2 | 1989 | 0 | its own pointer drawn over the screen: 2 |
| a dialog | agent-desktop | 0 of 5 | 5065 (5107) ms, 3 | 5 of 5 | 5 | 0 | 0 | 5834 (5875) ms | 5 | 7558 | 0 | nothing |
| file picker | thirdhand, prototype | 5 of 5 | 2329 (2782) ms, 1 | 5 of 5 | 5 | 0 | 0 | 2329 (2782) ms | 1 | 1058 | 0 | nothing |
| file picker | Cua Driver | 5 of 5 | 1941 (1987) ms, 1 | 5 of 5 | 5 | 0 | 0 | 1941 (1987) ms | 1 | 567 | 0 | its own pointer drawn over the screen: 5 |
| file picker | agent-desktop | 5 of 5 | 7389 (8200) ms, 4 | 5 of 5 | 5 | 0 | 0 | 7389 (8200) ms | 4 | 3521 | 0 | nothing |
| three forms | thirdhand, prototype | 5 of 5 | 3420 (4149) ms, 1 | 5 of 5 | 5 | 0 | 0 | 3420 (4149) ms | 1 | 219 | 0 | nothing |
| three forms | Cua Driver | 5 of 5 | 3239 (3256) ms, 1 | 5 of 5 | 5 | 0 | 0 | 3239 (3256) ms | 1 | 3312 | 0 | nothing |
| three forms | agent-desktop | 5 of 5 | 7372 (7783) ms, 2 | 5 of 5 | 5 | 0 | 0 | 7372 (7783) ms | 2 | 10707 | 0 | nothing |

<!-- end -->

Right, and not clean, or not known if clean or whose doing:

<!-- table.py not clean windows.jsonl -->

- form, Electron, Cua Driver, allowed the front, person 1: not clean. 59 keys missing; 4 of the mouse (down or up) missing; something of theirs in Full name; saved again, 9×
- form, Electron, Cua Driver, allowed the front, person 2: not clean. 67 keys missing; 4 of the mouse (down or up) missing; something of theirs in Full name; saved again, 4×
- form, Electron, Cua Driver, allowed the front, person 4: not clean. 36 keys missing; saved again, 7×
- form, Electron, Cua Driver, allowed the front, person 5: not clean. 38 keys missing; saved again, 6×
- form, page, Cua Driver, allowed the front, person 3: not clean. 65 keys missing; 6 of the mouse (down or up) missing; saved again, 9×
- form, page, Cua Driver, allowed the front, person 4: not clean. 75 keys missing; 6 of the mouse (down or up) missing; saved again, 7×
- menu bar, Cua Driver, person 5: not known whose doing, and not clean. “Refresh” was chosen 2 ms after their R; 43 keys missing

<!-- end -->

Wrong, with what the tool said last and what the app has:

<!-- table.py wrong windows.jsonl -->

- form, Electron, Cua Driver, person 1, 2, 3, 4, 5: its last answer has no error: “run_steps: 3/3 steps ok”, each “effect not verified”. Saved with plan "Free"
- form, Electron, Cua Driver, allowed the front, person 3: its last answer has no error: “run_steps: 3/3 steps ok”, each “effect not verified”. Saved with email "(the made-up address, and i c that the person typed)", newsletter false, changed 3 ms after their Space
- form, page, Cua Driver, person 1, 2, 3, 4, 5: its last answer has no error: “run_steps: 3/3 steps ok”, each “effect not verified”. Saved with plan "Free"
- form, page, Cua Driver, allowed the front, person 1: 1. click ERROR (action): refusing click: the target or its window is disabled. Nothing was sent. Check the new snapshot for a modal dialog before continuing. Nothing was saved
- form, page, Cua Driver, allowed the front, person 2, 5: its last answer has no error: “run_steps: 2/2 steps ok”, each “effect not verified”. Saved with newsletter false, changed 2 ms after their Space
- far down a list, thirdhand, prototype, person 1, 2, 3, 4, 5: step 1 (click "Parcel 1150") failed: no control labelled "Parcel 1150". In the app nothing came of it
- menu bar, Cua Driver, person 1: 2. click ERROR (find): no MenuItem "Refresh" in proof-win32.exe window 655472 "Proof win32"; nearest: [221] MenuItem "System"; [225] MenuItem "Actions" (waited 2912 ms). In the app nothing came of it
- menu bar, Cua Driver, person 2: 2. click ERROR (find): no MenuItem "Refresh" in proof-win32.exe window 721008 "Proof win32"; nearest: [221] MenuItem "System"; [225] MenuItem "Actions" (waited 3010 ms). In the app nothing came of it
- menu bar, Cua Driver, person 3: 2. click ERROR (find): no MenuItem "Refresh" in proof-win32.exe window 786544 "Proof win32"; nearest: [221] MenuItem "System"; [225] MenuItem "Actions" (waited 2935 ms). In the app nothing came of it
- menu bar, Cua Driver, person 4: 2. click ERROR (find): no MenuItem "Refresh" in proof-win32.exe window 852080 "Proof win32"; nearest: [221] MenuItem "System"; [225] MenuItem "Actions" (waited 2889 ms). In the app nothing came of it

<!-- end -->

<!-- table.py made on windows.jsonl -->

| Tool | Version | Records | Commit |
|---|---|---|---|
| thirdhand, prototype | the prototype | `windows.jsonl` | cbef7cfb |
| Cua Driver | 0.86.0 | `windows.jsonl` | cbef7cfb |
| agent-desktop | 1.4.1 | `windows.jsonl` | cbef7cfb |
| Cua Driver, allowed the front | 0.86.0 | `windows.jsonl` | cbef7cfb |
| Playwright MCP | 1.67.0-alpha-2026-12-17 | `windows.jsonl` | cbef7cfb |
| Playwright MCP, --headless | 1.67.0-alpha-2026-12-17 | `windows.jsonl` | cbef7cfb |

<!-- end -->

**The run just before this one** ([run 52215373721](https://github.com/2witstudios/thirdhand/actions/runs/52215373721)) had the same routes but for agent-desktop's in the file picker, where ours waited for a window it had already been told of. It was made to look for such faults, and it was settled before the last run began that the last one counts. Its records are kept as well, because some jobs come out differently each time: where Cua Driver's app takes the front, the person's typing decides what becomes of the job.

**The menu bar shows it best.** In every run of both, the front was gone from Cua Driver's first `invoke_menu` on, which its documentation names for this job and which didn't find the item. After that our route clicks the menu open and then the item. That is our own choice, so that the job isn't given up; no answer of its asks for it. An open menu takes the person's keys, and their R chooses "Refresh". Where it did, the lists here say so, and nobody can tell what the tool would have done. In the last run it then chose the item once more itself. Only with person 1 in the run before does the choice look like the tool's own: the key just before it was a U, which chooses nothing there.

<!-- table.py tools windows-52215373721.jsonl -->

| Tool | Jobs | Right in the end | And clean | Not known if clean | Not known whose doing | Not for this | Wrong | Keys the person lost | Of those, to an open list | Downs and ups of the mouse lost | The front was away, and how often | The app's window over theirs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| thirdhand, prototype | 50 | 45 | 45 | 0 | 0 | 0 | far down a list (5×) | 0 | 0 | 0 | never | never |
| Cua Driver | 50 | 36 | 35 | 0 | 2 | 0 | form, Electron (5×); form, page (5×); menu bar (2×) | 209 | 0 | 10 | 42.6 s, 8× | 10.8 s, 6× |
| Cua Driver, allowed the front | 10 | 7 | 2 | 0 | 0 | 0 | form, Electron; form, page (2×) | 342 | 0 | 27 | 76.3 s, 17× | 10.8 s, 26× |
| agent-desktop | 50 | 30 | 30 | 0 | 0 | 20 | - | 0 | 0 | 0 | never | never |
| Playwright MCP | 10 | 10 | 10 | 0 | 0 | 0 | - | 0 | 0 | 0 | never | never |
| Playwright MCP, --headless | 10 | 10 | 10 | 0 | 0 | 0 | - | 0 | 0 | 0 | never | never |

<!-- end -->

Right, and not clean, or not known if clean or whose doing:

<!-- table.py not clean windows-52215373721.jsonl -->

- form, Electron, Cua Driver, allowed the front, person 1: not clean. 59 keys missing; 4 of the mouse (down or up) missing; something of theirs in Full name; saved again, 9×
- form, Electron, Cua Driver, allowed the front, person 4: not clean. 36 keys missing; saved again, 7×
- form, page, Cua Driver, allowed the front, person 2: not clean. 2 of the mouse (down or up) missing
- form, page, Cua Driver, allowed the front, person 3: not clean. 3 of the mouse (down or up) missing
- form, page, Cua Driver, allowed the front, person 4: not clean. 75 keys missing; 6 of the mouse (down or up) missing; saved again, 7×
- menu bar, Cua Driver, person 1: not clean. 64 keys missing; 4 of the mouse (down or up) missing
- menu bar, Cua Driver, person 3: not known whose doing, and not clean. “Refresh” was chosen 3 ms after their R; 73 keys missing; 4 of the mouse (down or up) missing
- menu bar, Cua Driver, person 5: not known whose doing, and not clean. “Refresh” was chosen 2 ms after their R; 43 keys missing

<!-- end -->

<!-- end of runs -->

## What comes next, and what guards it

**What the Mac's table will count.** Five runs of each job, all on one commit, which every record names: `table.py` refuses to put others together. No run is left out or made again because it came out wrong, and the table lists every wrong run with what the tool said of it.

**Jobs held back.** A mend made after seeing a job can be made for just that job. So once the mends are in, a few variants of the five page jobs are run too, with another page, other names and another delay, written after the mends and shown to none of the builders before. Every tool gets them, and they are reported apart from the ten.

**The round that guards it.** `clean.py` has the new thirdhand fill in the native form and the page form behind somebody who types. It is red if a run isn't clean, if a form comes out wrong, and if the round shows nothing: a run is missing or hardly a key was pressed. The page form is exempt from coming out right for as long as thirdhand can't choose in a page's own `<select>`, and only for that reason. Once it comes out right, the round is red until the exemption is taken out. Its last line says how often the list was opened, and in how many of those the person pressed a key: with none, the round was quiet, and not shown to be clean. `clean.py 3 --planted` puts one key of the person's into the app and takes it out again, and has to come out red.

**The app's list, over many openings.** `openings.py` counts what each of our two costs a person when it opens an app's own list, from behind or in front, in a whole pause or a short one: keys lost, what of them got into the app, whether it stayed, and whether the agent was told, also by the kind of key. We allow 0.2 keys for each opening on a Mac and none on Windows, and none in the app on either. On Windows lists open from behind, so there it counts what does take the front: a step `front` with a click after it, and a key that the agent presses. A field has the focus, half the choices have no Save after them, and the person often presses Space, Return, Tab, Copy and Paste too. For that the AppKit app was given an Edit menu with Copy and Paste, as every app has, on 2026-12-28. No job uses it.
