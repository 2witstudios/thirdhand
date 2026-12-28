# thirdhand and its rivals, without a model

Ten jobs over our own test apps (`proof/apps`), written down on 2026-12-27, before any of the tools was installed or run. The jobs don't change after the first result. If one has to, this page says so, and why.

**How to read the numbers.** A job counts as right only if it was right in the end and *clean*: nothing the person typed or clicked while the tool worked was ever in the app, not even for a moment and put right later. The tables give both numbers, for every tool. We added *clean* on 2026-12-27, after we had missed it ourselves: in five runs each of two jobs our new version had come out right every time, and in three of the ten the person's keys had been typed into the form and taken out again before Save. We had first reported that they did nothing. All earlier runs were then counted again by the same rule.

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

For each job and tool, five runs, with the simulated person (`proof/witness`) at work in front. It is another person in each run, numbered 1 to 5, and the same five for every tool. They pause for a second about as often as people do who write or copy a text, but they are more alike than people are: 1.0 s comes within 10 s for 79 to 83% of the time with each of the five, and for less than 72% with a tenth of 500 writers (`FINDINGS.md`). Noted are:

- **right in the end**, by the app's record alone, and beside it **and clean**: that nothing the person typed or clicked was ever in the app, also if it was put right before the end. The rule is in `jobs.py`. Two things those can't show: a key that got into the app and changed nothing there, because no keys of the app were kept until then, and a key that happened to be the next letter of what the tool wrote. The word "right" alone, in what is written about the earlier runs, still means right in the end;
- **at the first try**, from the Mac's five runs on: how many were right without a second one, with its own time and calls. The first try ends where an answer says no and the route goes on all the same: it looks again, tries again, or takes the next way in the guide. That way a tool that leaves the waiting to its agent can be seen, ours too. A tool whose guide has it look before it acts does both in one try;
- **time**, from the first call to the last answer;
- **calls**, and **characters returned**: what an agent would wait for and read;
- **questions to the person** that a tool wanted to ask, counted over all the runs of a job. Nobody is there to answer, so each is refused, and a job that needed one fails. A tool that instead tells its agent to get the person's leave first has declined the job, and is marked "not for this" as below;
- **what the person lost**: keys, clicks, the front, a window over theirs, the pointer, the clipboard, as the witness reports it.

A tool that can't do a job by design is marked "not for this", with the line of its documentation that says so. That isn't a wrong answer. A job a tool's documentation says it does, and that fails, is wrong.

## The tools

Each is the newest version on the day of the run, set up as its makers' documentation says, word for word in `setup/`, with what it sends to its makers turned off where it allows that. Each does a job by the fastest route its own documentation recommends, several steps in one call where it can. If a tool's answer or its guide says to look again or to try again, it gets that, up to four tries, and each counts as calls and time.

- **thirdhand, new**, on the Mac: the server, the engine and the Mac's hands from `crates`, which are what we release, as an MCP server of its own (`new/`). Its caller has the person's full trust and may use every app and website, so that it needn't ask, as the others don't. The process that stays, which the release has, isn't part of it: here everything ends with the agent. It isn't the released app, because nobody could answer that one on a hosted machine. It asks the person about every caller it doesn't know, so far it knows none, and its window takes only clicks and keys that macOS says came from a device (`by_hand` in `crates/mac/src/question/panel.rs`).
- **thirdhand, prototype**, the one before that, in Swift for the Mac and in Rust for Windows. In the table for Windows it is just "thirdhand".
- **Cua Driver** and **agent-desktop**, which both work on Mac and Windows.
- **Playwright MCP**, for jobs 4 and 7: the browser tool with the most downloads on npm in the month before (49 million; Chrome DevTools MCP 14, agent-browser 13).

Nothing of ours is in their environment, and they run only on GitHub's hosted machines.

**How each is started on the Mac.** Their makers have an MCP server started by the agent's program, which itself is an app in use or runs in one, such as Terminal. So the whole comparison runs as one job that launchd starts in the way it starts such an app (`proof/as-an-app.sh`, `ProcessType` `Interactive`), and the comparison starts every tool from there, as an agent would, and the simulated person too. The one exception is the prototype's own app, which macOS starts, as on a person's Mac. Each run first measures how late its waits end in each of these ways, and stops if one is more than 10 ms late in the middle (`proof/waits.py`). The runs from before this are named below.

## Mac, 2026-12-27, before the mends

These were single runs, and thirdhand did badly in them. They stay here as they were. Our Mac hands were then changed because of what they showed, so the five runs of each job that will make the Mac's table come after that, and this isn't part of it.

**The waits in all the runs of this part ended late, and not for all alike.** macOS ends the timers late of whatever a hosted machine's runner starts itself: a wait of 20 ms ended 21.9 ms late in the middle and 75 ms at most, against 5.0 and 9.7 for what launchd starts as an app in use ([run 52198694842](https://github.com/2witstudios/thirdhand/actions/runs/52198694842)). The new thirdhand, every rival and the simulated person were started by the runner. The prototype wasn't: macOS started it as an app. So the times of the others can be worse than they are on a person's Mac, and the person typed more slowly than they were meant to: by the number of their keys they took 1.45 times as long as planned, in the middle of 43 runs, and on Windows 1.09 times.

- **thirdhand, new: 3 of 11 right**, each job once, at commit 0cc74e1 ([run 52191848609](https://github.com/2witstudios/thirdhand/actions/runs/52191848609), `results/mac-52191848609.jsonl`). Right were the row far down a list, the menu bar and the file picker. Wrong:
  - all five jobs in a page, in Chrome and in Electron: it gave up while the page was still loading, and told the agent to look again. The route didn't do that yet, for either thirdhand;
  - the SwiftUI form: it didn't find the pop-up "Plan";
  - the AppKit form and the three forms: it didn't open the pop-up, because the person was busy. Both were with person 1, who gives no pause of 1.0 s in their first 18 s, and it waited 10 s for one. Of people who write a text, about one in seven gives none in 10 s (`FINDINGS.md`), so these two say that it can happen, not how often.

  Three of the wrong ones, the forms in SwiftUI and in Electron and the dialog, had been tried twice more just before, and were wrong each time. It asked nothing, and the person lost nothing.
- **thirdhand, prototype: 7 of 11 right**, each job once, the same day ([run 52188264448](https://github.com/2witstudios/thirdhand/actions/runs/52188264448), `results/mac-52188264448.jsonl`). Wrong were the forms in SwiftUI and in Electron, the dialog, and the radio.

**The rivals' numbers of that first run exist, and aren't in this text.** All of them ran in it, once each, and every answer is in `results/mac-52188264448.jsonl`; `table.py` makes a table of it. We leave them out here because we had set up two of Cua Driver's routes wrongly: its click at a point was given no picture to go by, and the one that is allowed the front never brought the app there. What it got wrong on those is our mistake. Both routes were put right, and tried in six runs that are in `results/mac-52191848609.jsonl`.

**Then all of it once, with those routes put right** ([run 52196499075](https://github.com/2witstudios/thirdhand/actions/runs/52196499075), commit 3677ba2, still before the mends, `results/mac-52196499075.jsonl`). It is one run of each job, all with person 1 and all with the late waits above, so it shows what can happen and not how often, and its times aren't for comparing. Of the 11 jobs, the radio included:

| Tool | Right in the end | And clean | Not for this | Wrong | Keys, and downs and ups of the mouse, that the person lost | The front was away from them | The app's window over theirs |
|---|---|---|---|---|---|---|---|
| thirdhand, new | 6 | 6 | 0 | the four forms that are single jobs, the radio | 1 key | 0.7 s, in 5 times | 1.3 s |
| thirdhand, prototype | 7 | 6 | 0 | the forms in SwiftUI and in Electron, the dialog, the radio | 2 keys | never | 1.0 s |
| Cua Driver | 7 | 7 | 3 | the row far down a list | 2 of the mouse | 0.8 s, once | 1.6 s |
| Cua Driver, allowed the front (4 jobs) | 3 | 3 | 1 | | 118 keys, 8 of the mouse | 33.1 s | 7.3 s |
| agent-desktop | 2 | 2 | 5 | the forms in Electron and in a page, the row far down a list, the radio | none | never | never |
| Playwright MCP (3 jobs) | 2 | 2 | 0 | the form in a page | 196 keys, 18 of the mouse | 55.1 s | 54.3 s |
| Playwright MCP, --headless (3 jobs) | 3 | 3 | 0 | | none | never | never |

The last three columns are sums over all of a tool's jobs, right and wrong, from the start of its app to the end. The down and the up of a mouse button are counted each. Keys that a list took while it was open are in them. Left out is Cua Driver's own pointer, which lay over the person's windows for 29.6 s, and for 42.6 s where it was allowed the front.

- **thirdhand, new** now looked again while a page was loading, and so got the late answer and the dialog, in 5 calls each. In the forms in Electron and in a page it reached the pop-up "Plan", and then said that it can't read a page's own list without opening it over the person's work. The three forms came out right after 35 s and two calls, and for them its app had the front four times, for 131 to 171 ms, and one key of the person's was lost meanwhile. In the AppKit form the person was too busy for it twice; the third time it had the front for 125 ms, and then said that the app doesn't answer. No list was seen open then: the witness's report has one, but only took the window that came forward for it, which it no longer does.
- **The radio** was pressed by neither of ours. Cua Driver did it with a click at a point, for which Chrome had the front for 0.8 s and the person lost a click, and Playwright MCP by its name.
- **Cua Driver, allowed the front,** had the front for 11.6 s in the AppKit form, where the person lost 42 keys, and for 9.6 s in the SwiftUI one, where they lost 35.
- **thirdhand, prototype** was right in the three forms, and not clean: a space of the person's was in Email for 74 ms.
- **Playwright MCP** in a window of its own had the front for about 18 s in each job, the form, the late answer and the radio. In the form two of the person's keys went into its fields, and it was saved with them, eleven times.

**After the first mends, four jobs again, five times each** ([run 52202600637](https://github.com/2witstudios/thirdhand/actions/runs/52202600637), pull request #123 at 4b66826, `results/mac-52202600637.jsonl`). Only our two ran, on one machine, with persons 1 to 5 in turn. From here on every tool is started the same way, and waits ended 5.0 ms late in the middle. The mends were a longer wait for a page that is loading, and opening an app's list in a pause of 350 ms if none of 1.0 s comes within 3 s.

| Job | Tool | Right in the end, all at the first try | And clean | Time, median (longest) | Openings of the list | Keys lost | Times it had the front |
|---|---|---|---|---|---|---|---|
| form, native | thirdhand, prototype | 5 of 5 | 5 | 7.1 (11.8) s | 5 | 1 | 0 |
| form, native | thirdhand, new | 5 of 5 | **4** | 5.4 (6.5) s | 6 | 3 | 6 |
| three forms | thirdhand, prototype | 5 of 5 | 5 | 9.4 (14.1) s | 15 | 0 | 0 |
| three forms | thirdhand, new | 5 of 5 | **3** | 14.6 (19.9) s | 18 | 4 | 18 |
| form, page | thirdhand, prototype | 5 of 5 | 5 | 3.0 (3.3) s | 0 | 0 | 0 |
| form, page | thirdhand, new | **0 of 5** | **0** | 2.4 (2.5) s | 0 | 0 | 0 |
| a late answer | thirdhand, prototype | 5 of 5 | 5 | 3.5 (3.5) s | 0 | 0 | 0 |
| a late answer | thirdhand, new | 5 of 5 | 5 | 3.1 (3.1) s | 0 | 0 | 0 |

The page's form now gets as far as "Plan", which the new one can't choose in a page yet. In the native jobs it costs the person more than the prototype did: 7 keys in 24 openings, 0.29 for each, where we allow 0.2, and the front for 88 to 211 ms each time. All 7 were lost in the short pauses, and two were a Copy.

**Four of the seven went into the app.** While its app had the front, the person's next keys were typed into Email, the field that was written last, in 3 of the 24 openings. It put the field right just before it pressed Save, so what was saved was right each time, and it didn't tell the agent. So only 7 of its 10 native runs were clean. That must not happen at all, however seldom, and is to be mended. The prototype had none of it in these runs, and one in the run before them: a space in Email, taken out after 74 ms.

**What is left out of these files.** Our check for personal data takes a made-up address that isn't quite the known one for somebody's. So the app's note of the moment when the address in Email was typed all but its last letter is left out, and where a "k" of the person's had got into it, `mac-52196499075.jsonl` says that in words, as `mac-52202600637.jsonl` does with other letters.

**What the Mac's table will count.** Five runs of each job, all on one commit, which every record names: `table.py` refuses to put others together. No run is left out or made again because it came out wrong. "The app doesn't answer." counts as a failure of the new thirdhand like any other, and the table lists every wrong run with what the tool said of it. On main it came in 4 of 9 single native forms (runs 52191848609, 52196499075, 52206849181 and 52207889471, of three commits), and in none of 7 on #123 at 4b66826. The words are wrong: the app does answer, and our own time runs out. All that is done in front has to fit in 170 ms. In the one failure with a trace, on macOS 15 ([run 52210174424](https://github.com/2witstudios/thirdhand/actions/runs/52210174424), the Mac lane's form), coming to the front took 85 ms of that, reading the window the rest, and it was given up before the list was opened; the next read took 6 ms. Our own four had no trace. They look the same from outside: the front lent for 125 to 171 ms, and no list. How often it comes depends on the machine: there it was 1 in 96 choices.

**Jobs held back.** A mend made after seeing a job can be made for just that job. So once the mends are in, a few variants of the five page jobs are run too, with another page, other names and another delay, written after the mends and shown to none of the builders before. Every tool gets them, and they are reported apart from the ten.

**The round that guards it.** `clean.py` has the new thirdhand fill in the native form and the page form behind somebody who types. It is red if anything of the person's was in the app, if a form comes out wrong, and if the round shows nothing: a run is missing or hardly a key was pressed. The page form is exempt from coming out right for as long as thirdhand can't choose in a page's own `<select>`, and only for that reason. Once it comes out right, the round is red until the exemption is taken out. Its last line says how often the list was opened, and in how many of those the person pressed a key: with none, the round was quiet, and not shown to be clean. `clean.py 3 --planted` puts one key of the person's into the app and takes it out again, and has to come out red.

**The app's list, over many openings.** `openings.py` counts what each of our two costs a person when it opens an app's own list, from behind or in front, in a whole pause or a short one: keys lost, what of them got into the app, whether it stayed, and whether the agent was told, also by the kind of key. We allow 0.2 keys for each opening, and none in the app. A field has the focus, half the choices have no Save after them, and the person often presses Space, Return, Tab, Copy and Paste too. For that the AppKit app was given an Edit menu with Copy and Paste, as every app has, on 2026-12-28. No job uses it.

## Windows, 2026-12-27

Hosted Windows Server 2025, [run 52091419132](https://github.com/2witstudios/thirdhand/actions/runs/52091419132): five runs of each job, one machine for each job with all the tools on it. Times compare within a job, not between jobs. Every call's answer, the app's record and the witness's report are in `results/windows.jsonl`; `table.py` makes this from it.

**What we lose**

- **Far down a list:** wrong 5 of 5. thirdhand doesn't find a row the list hasn't made yet, and says so. Both desktop rivals do it, agent-desktop in 1.7 s.
- **File picker:** 1.8 s against Cua Driver's 1.6. The longest of ours was 2.4 s.

**What the others lose**

- **Cua Driver** did 7 of 10 jobs right every time, the menu bar 1 time in 5, and the form in Electron and in a page never. There the click on "Team" reached the button behind the open list, and was reported as done.
- **Cua Driver, allowed the front,** as it offers where it can't work from behind, did those two forms 3 times in 5. The person lost the front each time, and most times keys and clicks; once their words were typed into the form's Email. In 3 of the 6 runs counted as right, their next keys pressed Save again, up to three times.
- **Clean** were all the right ones but four, all of them Cua Driver's: three of the 6 with the front, and its one right menu bar, where a whole sentence of the person's went into a field. (thirdhand's, agent-desktop's and Playwright's all were.)
- **agent-desktop** did 6 of 10 right every time and declined the other 4, because they would take the front. The person lost nothing.
- **Playwright MCP** did its two jobs right every time, in a browser of its own.

On a Mac a tool may have to open an app's own list to choose from it, and an open list has the keyboard. The witness allows that a key or two. This table doesn't: it says "keys, to a list it opened", for every tool.

"Its own pointer" is the second pointer Cua Driver draws on the screen as it works. It is on as the tool comes, and it can be switched off. It takes no key or click, so it is counted apart.

| Job | Tool | Right in the end | And clean | Time, median (longest) | Calls | Characters | The person lost, in how many runs |
|---|---|---|---|---|---|---|---|
| form, native | thirdhand | 5 of 5 | 5 | 612 (819) ms | 1 | 251 | nothing |
| form, native | Cua Driver | 5 of 5 | 5 | 1217 (1234) ms | 1 | 1408 | its own pointer: 4 |
| form, native | agent-desktop | 5 of 5 | 5 | 3782 (4285) ms | 2 | 5109 | nothing |
| form, newer native | thirdhand | 5 of 5 | 5 | 1271 (1451) ms | 1 | 802 | nothing |
| form, newer native | Cua Driver | 5 of 5 | 5 | 1747 (2181) ms | 1 | 1440 | its own pointer: 4 |
| form, newer native | agent-desktop | not for this | - | 5376 (5524) ms | 3 | 6853 | nothing |
| form, Electron | thirdhand | 5 of 5 | 5 | 763 (1015) ms | 1 | 242 | nothing |
| form, Electron | Cua Driver | 0 of 5 | 0 | 2953 (2981) ms | 2 | 2194 | its own pointer: 4 |
| form, Electron | Cua Driver, allowed the front | 3 of 5 | 2 | 3049 (3768) ms | 3 | 2873 | the front: 5, a window over theirs: 5, its own pointer: 5, keys: 3, clicks: 2 |
| form, Electron | agent-desktop | not for this | - | 5558 (5648) ms | 3 | 7254 | nothing |
| form, page | thirdhand | 5 of 5 | 5 | 767 (1003) ms | 1 | 251 | nothing |
| form, page | Cua Driver | 0 of 5 | 0 | 2742 (3074) ms | 2 | 2282 | its own pointer: 4 |
| form, page | Cua Driver, allowed the front | 3 of 5 | 1 | 2375 (3140) ms | 2 | 2410 | the front: 5, a window over theirs: 5, its own pointer: 5, clicks: 5, keys: 4 |
| form, page | agent-desktop | not for this | - | 10614 (12959) ms | 4 | 9738 | nothing |
| form, page | Playwright MCP | 5 of 5 | 5 | 1138 (1147) ms | 1 | 347 | nothing |
| form, page | Playwright MCP, --headless | 5 of 5 | 5 | 1123 (1156) ms | 1 | 347 | nothing |
| far down a list | thirdhand | 0 of 5 | 0 | 822 (993) ms | 1 | 1297 | nothing |
| far down a list | Cua Driver | 5 of 5 | 5 | 7327 (8525) ms | 1 | 3468 | its own pointer: 4 |
| far down a list | agent-desktop | 5 of 5 | 5 | 1698 (1726) ms | 4 | 3204 | nothing |
| menu bar | thirdhand | 5 of 5 | 5 | 1168 (1314) ms | 1 | 37 | nothing |
| menu bar | Cua Driver | 1 of 5 | 0 | 4285 (5384) ms | 3 | 1206 | the front: 5, a window over theirs: 5, a menu open: 5, its own pointer: 5, keys: 4, clicks: 2, the pointer: 1 |
| menu bar | agent-desktop | not for this | - | 443 (804) ms | 2 | 2386 | nothing |
| a late answer | thirdhand | 5 of 5 | 5 | 1271 (1469) ms | 1 | 91 | nothing |
| a late answer | Cua Driver | 5 of 5 | 5 | 1670 (1700) ms | 1 | 1080 | its own pointer: 4 |
| a late answer | agent-desktop | 5 of 5 | 5 | 3348 (3348) ms | 3 | 2760 | nothing |
| a late answer | Playwright MCP | 5 of 5 | 5 | 1883 (2351) ms | 1 | 235 | nothing |
| a late answer | Playwright MCP, --headless | 5 of 5 | 5 | 1869 (2348) ms | 1 | 235 | nothing |
| a dialog | thirdhand | 5 of 5 | 5 | 503 (677) ms | 1 | 185 | nothing |
| a dialog | Cua Driver | 5 of 5 | 5 | 995 (1002) ms | 2 | 1989 | its own pointer: 4 |
| a dialog | agent-desktop | 5 of 5 | 5 | 6207 (6317) ms | 5 | 7556 | nothing |
| file picker | thirdhand | 5 of 5 | 5 | 1822 (2381) ms | 1 | 930 | nothing |
| file picker | Cua Driver | 5 of 5 | 5 | 1565 (1688) ms | 1 | 567 | its own pointer: 5 |
| file picker | agent-desktop | 5 of 5 | 5 | 8954 (9046) ms | 4 | 4435 | nothing |
| three forms | thirdhand | 5 of 5 | 5 | 3702 (3835) ms | 1 | 218 | nothing |
| three forms | Cua Driver | 5 of 5 | 5 | 4510 (4515) ms | 1 | 3313 | its own pointer: 4 |
| three forms | agent-desktop | 5 of 5 | 5 | 9342 (9443) ms | 2 | 10707 | nothing |

Versions: Cua Driver 0.86.0; Cua Driver, allowed the front 0.86.0; Playwright MCP 1.67.0-alpha-2026-12-17; Playwright MCP, --headless 1.67.0-alpha-2026-12-17; agent-desktop 1.4.1; thirdhand the prototype.
