# thirdhand and its rivals, without a model

Ten jobs over our own test apps (`proof/apps`), written down on 2026-12-27, before any of the tools was installed or run. The jobs don't change after the first result. If one has to, this page says so, and why.

**How to read the numbers.** A job counts as right only if it was right in the end and *clean*. Not clean is every run in which something the person typed or clicked was in the app, even for a moment and put right later, or in which a key or click of theirs never reached their own window, wherever it went. If only an open list took it, nobody can know: no app's record has the keys pressed in a list. Those runs have a column of their own and are never counted as clean. The rule is the same for every tool, ours too, and one function decides it (`state` in `jobs.py`).

We got this wrong three times on 2026-12-27, before anybody else had used the numbers. First we said that keys which had been typed into the form and taken out again had done nothing. Then we called runs clean in which the person's clicks were in the app. Then we did so where a key had gone to an open list. `clean.py check` has a made-up record for each of the three, and all published runs were counted again.

**Every number here about a run is written by `table.py` from the records in `results/`,** and a check fails if one differs or was typed by hand.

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

- **right in the end**, by the app's record alone, and beside it **and clean**, as said above. A form's values are held against that form's own, also where three are filled in one after the other. What a tool does wrong by itself, while the person loses nothing, isn't counted against clean. One thing can't be seen: a key that happened to be the next letter of what the tool wrote;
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

Two more faults of ours were in how a run began, and made rivals look as if they cost the person more than they do:

- Each tool's server went on from one run to the next. Cua Driver's own pointer stays where it was until its next call, so it lay over the person's windows when the next run began, and we counted it there. Now every tool's server is started anew for each run, before the person begins, and its start isn't in the time;
- Playwright's browser was opened while the person was already at work, though every other tool gets its app opened before. On the Mac that took the front and didn't give it back, and we counted every key lost to it. Now it is opened before the person begins. Whoever uses it with a browser that is seen will meet this once, when it opens.

All the rivals' runs were then made again, and the new ones replace all the earlier ones, whether better or worse.

Our own two tools' failed answers were read in the same way. They name no way on that our routes leave out now. The first run on the Mac, where a page was still loading or the person was busy, was from before our routes followed that.

**The order of the tools is fixed, ours first.** Whatever is cold on a machine is paid by the first one. That can only cost us, and shows in the longest time more than in the median.

- **thirdhand, new**, on the Mac: the server, the engine and the Mac's hands from `crates`, which are what we release, as an MCP server of its own (`new/`). Its caller has the person's full trust and may use every app and website, so that it needn't ask, as the others don't. The process that stays, which the release has, isn't part of it: here everything ends with the agent. It isn't the released app, because nobody could answer that one on a hosted machine. It asks the person about every caller it doesn't know, so far it knows none, and its window takes only clicks and keys that macOS says came from a device (`by_hand` in `crates/mac/src/question/panel.rs`).
- **thirdhand, prototype**, the one before that, in Swift for the Mac and in Rust for Windows. In the table for Windows it is just "thirdhand".
- **Cua Driver** and **agent-desktop**, which both work on Mac and Windows.
- **Playwright MCP**, for jobs 4 and 7: the browser tool with the most downloads on npm in the month before (49 million; Chrome DevTools MCP 14, agent-browser 13).

Nothing of ours is in their environment, and they run only on GitHub's hosted machines.

**How each is started on the Mac.** Their makers have an MCP server started by the agent's program, which itself is an app in use or runs in one, such as Terminal. So the whole comparison runs as one job that launchd starts in the way it starts such an app (`proof/as-an-app.sh`, `ProcessType` `Interactive`), and the comparison starts every tool from there, as an agent would, and the simulated person too. The one exception is the prototype's own app, which macOS starts, as on a person's Mac. Each run first measures how late its waits end in each of these ways, and stops if one is more than 10 ms late in the middle (`proof/waits.py`). The runs from before this are named below.

<!-- runs -->
## Mac, before the mends

This isn't the Mac's table. That will be five runs of each job, on one commit, after the mends to our Mac hands that these runs led to.

**Each job once, all with person 1.** It shows what can happen and not how often. Ours are from [run 52196499075](https://github.com/2witstudios/thirdhand/actions/runs/52196499075), and the rivals' are from MACRUNLINK, with our faults named above put right. The radio is among the jobs.

<!-- table.py tools MACFILES -->
<!-- end -->

On these runs Cua Driver does more of the jobs right and clean than either of ours. The last columns are sums over all of a tool's jobs, right and wrong, from the start of its app to the end. The down and the up of a mouse button are counted each. Cua Driver's own pointer, which it draws over the screen, is left out.

Right, and not clean, or not known:

<!-- table.py not clean MACFILES -->
<!-- end -->

Wrong, with what the tool said of it:

<!-- table.py wrong MACFILES -->
<!-- end -->

Each tool's version and records:

<!-- table.py made on MACFILES -->
<!-- end -->

**The times of these runs aren't for comparing.** In run 52196499075 the waits of all but the prototype ended late: macOS does that to whatever a hosted machine's runner starts itself ([run 52198694842](https://github.com/2witstudios/thirdhand/actions/runs/52198694842)). From run 52202600637 on everything is started as an app in use, and `proof/waits.py` measures it before each run.

**The runs before that** are in `results/mac-52188264448.jsonl` and `results/mac-52191848609.jsonl`, and nothing here is made from the rivals' part of them: our routes were wrong for them in more ways than one.

**After the first mends, four jobs again, five times each** ([run 52202600637](https://github.com/2witstudios/thirdhand/actions/runs/52202600637), pull request #123 at `4b66826`). Only our two ran, on one machine. The mends were a longer wait for a page that is loading, and opening an app's list in a short pause if no whole one comes.

<!-- table.py lists mac-52202600637.jsonl -->
<!-- end -->

<!-- table.py not clean mac-52202600637.jsonl -->
<!-- end -->

The new one can't choose in a page's own list yet. In the native jobs it costs the person more keys for each opening than the prototype, and more than the limit we set. While its app had the front, the person's next keys were typed into Email, the field that was written last. It put the field right just before it pressed Save, so what was saved was right each time, and it didn't tell the agent. That must not happen at all, however seldom, and is to be mended.

**"The app doesn't answer."** counts as a failure of the new thirdhand like any other. How often the native form ended so, over all its runs so far:

<!-- table.py no answer all mac-52191848609.jsonl mac-52196499075.jsonl mac-52206849181.jsonl mac-52207889471.jsonl mac-52202600637.jsonl -->
<!-- end -->

One of those in `mac-52207889471.jsonl` had a fault put into it on purpose, a key of the person's in Email, which has nothing to do with this. The words are wrong: the app does answer, and our own time runs out. [Run 52210174424](https://github.com/2witstudios/thirdhand/actions/runs/52210174424), the Mac lane's, has the only failure with a trace: half the time went by until the app was in front, the rest on reading the window, and the list was never opened. Ours had no trace, and look the same from outside.

**What is left out of these files.** Our check for personal data takes a made-up address that isn't quite the known one for somebody's. So the app's note of the moment when the address in Email was typed all but its last letter is left out, and where a letter of the person's had got into it, the files say that in words.

## Windows, 2026-12-28

Hosted Windows Server 2025, [run 52217694322](https://github.com/2witstudios/thirdhand/actions/runs/52217694322): five runs of each job, one machine for each job with all the tools on it. Times compare within a job, not between jobs. These runs replace all of those from the day before, for every tool.

<!-- table.py tools windows.jsonl -->
<!-- end -->

"Not for this" is a job that a tool declines by design. "Its own pointer" is the second pointer Cua Driver draws on the screen as it works. It is on as the tool comes, and it can be switched off. It takes no key or click, so it is counted apart.

<!-- table.py jobs windows.jsonl -->
<!-- end -->

Right, and not clean, or not known:

<!-- table.py not clean windows.jsonl -->
<!-- end -->

Wrong, with what the tool said of it:

<!-- table.py wrong windows.jsonl -->
<!-- end -->

<!-- table.py made on windows.jsonl -->
<!-- end -->

**The run just before this one** ([run 52215373721](https://github.com/2witstudios/thirdhand/actions/runs/52215373721)) had the same routes but for agent-desktop's in the file picker, where ours waited for a window it had already been told of. It was made to look for such faults, and it was settled before the last run began that the last one counts. Its records are kept as well, because some jobs come out differently each time: where Cua Driver's app takes the front, the person's typing decides what becomes of the job.

<!-- table.py tools windows-52215373721.jsonl -->
<!-- end -->

Right, and not clean, or not known:

<!-- table.py not clean windows-52215373721.jsonl -->
<!-- end -->

<!-- end of runs -->

## What comes next, and what guards it

**What the Mac's table will count.** Five runs of each job, all on one commit, which every record names: `table.py` refuses to put others together. No run is left out or made again because it came out wrong, and the table lists every wrong run with what the tool said of it.

**Jobs held back.** A mend made after seeing a job can be made for just that job. So once the mends are in, a few variants of the five page jobs are run too, with another page, other names and another delay, written after the mends and shown to none of the builders before. Every tool gets them, and they are reported apart from the ten.

**The round that guards it.** `clean.py` has the new thirdhand fill in the native form and the page form behind somebody who types. It is red if a run isn't clean, if a form comes out wrong, and if the round shows nothing: a run is missing or hardly a key was pressed. The page form is exempt from coming out right for as long as thirdhand can't choose in a page's own `<select>`, and only for that reason. Once it comes out right, the round is red until the exemption is taken out. Its last line says how often the list was opened, and in how many of those the person pressed a key: with none, the round was quiet, and not shown to be clean. `clean.py 3 --planted` puts one key of the person's into the app and takes it out again, and has to come out red.

**The app's list, over many openings.** `openings.py` counts what each of our two costs a person when it opens an app's own list, from behind or in front, in a whole pause or a short one: keys lost, what of them got into the app, whether it stayed, and whether the agent was told, also by the kind of key. We allow 0.2 keys for each opening, and none in the app. A field has the focus, half the choices have no Save after them, and the person often presses Space, Return, Tab, Copy and Paste too. For that the AppKit app was given an Edit menu with Copy and Paste, as every app has, on 2026-12-28. No job uses it.
