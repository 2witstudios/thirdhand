# Findings (macOS prototype)

Measured on one Mac with Claude Sonnet 5.6 on 2026-12-25 unless marked as a guess. These are our own test apps, so the numbers show progress, not standing against other tools.

| Job | Before | After |
|---|---|---|
| Mark 4 of 60 look-alike orders | 64.5 s, 31 turns | 10.0 s, 4 turns |
| Six settings over three tabs | 35.6 s, 13–19 turns | 12.1 s, 6–8 turns |
| Add six contacts, one refused | 21.9 s, 9–10 turns, 1 of 2 right | 18.1 s, 5 turns, 3 of 3 right |

Before: 2 runs each. After: 3 runs each.

- **Show whole lists, not the visible part.** The agent paged through 60 rows with about 170 key presses a run.
- **Reading costs about 1 ms per element.** Re-reading a 60-row table between steps made 8 clicks take 32 s; re-reading only visible rows, 1.5 s.
- **Say what happened between steps.** An error that came and went inside a batch was typed over, and caused the only wrong result.
- **A wait should end when the app has answered with something else,** not at its time limit.
- **Set values outright.** Without a way to set a slider, the agent spent about ten turns on arrow keys.
- **An app just sent to the background still calls its menu items enabled for up to a second or so, and ignores them.** Saves were lost silently.
- **A question on screen stops every other app coming forward,** so one agent's approval blocks the others' saves. Another reason to ask somewhere else.
- **Asked to mark risky steps, the model over-marks** (2 of 3 runs, an ordinary button) until told when not to.
- **Let steps name controls that aren't on screen yet.** The settings job went from 6–8 turns and about 12 s (6 runs) to 6 turns and 9 s (4 runs).
- **Show settings left behind on other tabs.** On Windows this cut the reopening of tabs to check (8 turns to 6 in 6 of 8 runs). On the Mac the time didn't change (6 turns and 9 s, 5 runs).
- **Offered a way to the front, the model takes it when a step fails.** On a real site it brought Chrome forward and then waited 25 s there. The front is now given back before any wait.
- **What a window showed before a click has to come from the read that found its control.** Once in 50 fresh starts of Electron on Windows, the picture from before had only the bare window, 3 lines. The control was found by reading again, and then the page's 224 lines were taken for the answer to the click. The next step typed 85 ms after it, and was wiped when the real answer came at 700 ms ([run 52116005456](https://github.com/2witstudios/thirdhand/actions/runs/52116005456)). So, for ending a wait early:
  - Compare with the read in which the control was found, right before the press.
  - A page or a part of a window that only now becomes readable is no answer, and neither is its announcement.
  - Otherwise a changed line ends the wait at the right moment: 49 of 49. Any changed line does, so a clock or a counter in the window would end it too early [not measured].
- **A pop-up shows its new value about 180 ms before its menu has closed, and a choice made in between is lost.** 6 of 30 quick choices went missing while the answer said ok. Waiting for the menu to go: 0 of 30, at about 0.5 s a choice instead of 0.3.
- **Never in front, checked:** sampled through the whole suite, only TextEdit came forward, for its saves.

## Hosted Macs

- **2026-12-27: `open` waits for as long as macOS has a question about the app.** GitHub's image has a Chrome marked as downloaded, so the first launch asked "Are you sure you want to open it?" and the suite hung until it was cancelled. `look` opens apps the same way, so a newly downloaded app would hold up an agent's call just as long [guess: not tried].
- **2026-12-27: while macOS has a question on the screen, no app can be brought forward.** It asked whether "Python" may find devices on local networks, because of the small server our test page comes from [guess: it looks up the computer's name as it starts]. After that, 24 of 24 saves that need the front failed with "macOS didn't bring the app forward" (macOS 26.7). The answers were right not to claim the save, and could say that a question is in the way.
- **A Chrome just started there takes more than 4 s to show its page,** the longest we waited. The answer then had the address bar and no page, and didn't say so. We now wait up to 10 s, and go on as soon as the page is there.

## The front on macOS 26

Measured on hosted macOS 26.7 on 2026-12-27, judged by the window server.

- **Setting `AXFrontmost` on a Finder without a window says it worked and does nothing.** Finder without a window: 0 of 10. With one: 10 of 10. `NSRunningApplication.activate` worked both times, 10 of 10, in at most 60 ms. TextEdit had kept the front for up to 5.7 s because of this.
- **`open -g` doesn't keep TextEdit behind.** Not running before, it came forward by itself 12 of 12 times, 160 to 290 ms after the command, with a file or without. `NSWorkspace` with `activates = false` didn't stop it either (6 of 6), with Finder in front. With a test app of ours in front it stayed behind, in one try. What decides it isn't known.
- **An answer isn't proof.** Others report `activate` ignored on macOS 27 as well, so read who is in front afterwards.

## Pop-ups behind someone

Measured on hosted macOS 26 on 2026-12-27, 30 choices for each way, while a simulated person typed in front. Their typing is made up; the pause below comes from people.

- **An open list has the person's keyboard, even when its app stays behind,** and brings the app's window over theirs. That can't be avoided, only made short and well timed.
- **An app's own list needs opening once.** Its items stay known afterwards, and pressing one while the list is shut works, in 46 to 94 ms. An item is a place in the list and no name, so the name is read again just before the press.

| | Right | Their keys lost | List open, median (longest) | Their window covered |
|---|---|---|---|---|
| AppKit, opened for each choice, in a pause | 30 of 30 | 2 of 364 | 31 (58) ms | not measured |
| SwiftUI, the same | 30 of 30 | 3 of 376 | 34 (372) ms | 47 (398) ms |
| Electron, the same | 30 of 30 | 19 of 396 | 274 (393) ms | their order kept in 29 of 30 |
| **Electron, the name typed into the shut list** | 30 of 30 | 0 of 396 | never open | never |
| **Chrome, the same** | all | 0 of 410 | never open | never |

- **So a page's list is typed into, and never opened by `choose`.** A page's shut list tells only the option it shows, so `click` opens it to list them.
- **Chrome takes letters typed within about a second for one word,** ignores `AXCancel` on an open list, and shuts it on Escape. Its shut list has the shown option as a direct child, with no menu around it; the menu is there only while it is open.
- **On the way to a longer name the page is told of the shorter one.** Typing "Team yearly" told the page "Team" first and then "Team yearly". Other choices, "Developer Tools" too, told it nothing else.
- **An open list takes keys for 37 ms on average** (95% range 32 to 42), over 60 openings in AppKit and SwiftUI with keys running across them. It was on the screen for 39 ms on average, 33 in the median.
- **When to open: after 1.0 s without a key.** From a published model of pauses in typing (Roeser, De Maeyer, Leijten and Van Waes, "Modelling typing disfluencies using Bayesian mixture models", doi 10.1007/s11145-021-10203-z; the numbers for copied words, their σ read as that of the logarithm). With 37 ms it gives these keys lost in 50 openings: 6.4 after 0.3 s, 3.7 after 0.5, 3.2 after 0.7, 2.6 after 1.0 and 2.1 after 1.5. From 1.0 s on, waiting longer saves less than one key in 50 openings. It is close: at 32 ms, 0.7 s would do.
- **macOS tells another process of a key within 13 ms** (40 keys, both ways to ask), so a pause is as long as it says.
- **A pointer on its way is a click to come.** Counting only keys and buttons, one of 20 openings came just as the simulated person's hand moved to a click. The app's window was over theirs, and the click went into it and brought the app to the front. So movement counts as well, and an opening is broken off when the pointer moves before the list is read.
- **If we die while a list is open, it stays open.** So a second process watches from before the opening, and shuts it. Killed at each moment, SwiftUI's list was shut, their windows were in order and all typing arrived.
- **The keyboard goes before the list shows.** From their window losing it until the list was shut took 61 ms in the median, 90 at most, over 168 openings on macOS 26, and 105 at most over 166 on macOS 15. The list was there 23 to 51 ms after the press. So an opening is counted from the lost keyboard.
- **If no pause of 1.0 s comes within 10 s, a gap of 0.15 s has to do.** That is the rule as measured: 50 runs in a row with a simulated person on macOS 26 ([run 52110144413](https://github.com/2witstudios/thirdhand/actions/runs/52110144413)) and on macOS 15 ([run 52120921756](https://github.com/2witstudios/thirdhand/actions/runs/52120921756)), and every opening in them:

  | Pause at the press | macOS 26: openings | took a key | macOS 15: openings | took a key |
  |---|---|---|---|---|
  | 1.0 s or more | 132 | 3 | 132 | 4 |
  | 0.17 to 0.96 s | 10 | 0 | 9 | 0 |
  | 0.15 to 0.16 s | 26 | 5 | 25 | 11 |

  In those runs none took two, and no click was lost. All together it is 0.05 keys for each opening on macOS 26 and 0.09 on macOS 15; 0.2 is allowed.
- **The rule that follows, decided on 2026-12-27 and not measured yet:** for an app's own list, 1.0 s for up to 3 s, then the first pause of 0.35 s in up to 10 s more, and the answer says so. (Before, 0.25 s for 3 s and then 0.15 s was meant to follow.) In the two runs of the table above, together, the shortest gaps took a key in 16 of 51 openings and the longer ones in 0 of 19, which still allows for up to 15% (95%, worked out).
- 2026-12-28 [M] **The prototype still takes a gap of 0.15 s, so its openings are over the limit now and then, and one opening can take two keys.** On macOS 26, 14 openings took 4 keys, 0.29 for each where 0.2 is allowed ([run 52230932775](https://github.com/2witstudios/thirdhand/actions/runs/52230932775)). All four went in gaps of 157 to 159 ms: one, two and one, in 3 of the 5 openings without a pause of 1.0 s. The 9 in a full pause took none. The prototype is replaced and not mended, so the limit is judged only when its check is started by hand. It wasn't changed.
- **People who type do give a pause of 1.0 s, and it isn't free either.** Worked out by `proof/witness/pauses.py` from published timings of people writing an essay ([KLiCKe](https://github.com/terryyutian/KLiCKe-Corpus)) and of others copying a text ([neuroQWERTY MIT-CSXPD](https://physionet.org/content/nqmitcsxpd/1.0.0/), those without Parkinson's). It keeps the sums of each group in `pauses.json`, and `proof/rivals/table.py` writes these three tables from them. The agent comes at any moment less than 1.0 s after a key or click; the mean over the people:

<!-- table.py pauses -->

| | Writing, 500 people | Copying, 56 people | Our simulated person |
|---|---|---|---|
| 1.0 s comes within 3, 5, 10 s | 50, 67, 86% | 58, 74, 89% | 41, 59, 83% |
| for a tenth of them, 1.0 s comes within 10 s in less than | 72% | 72% | 79% |
| 0.35 s comes within 10 s | 99.7% | 99.9% | 100.0% |
| Keys lost in 100 openings after 1 s, and at worst | 3.2 (9.4) | 4.8 (13.1) | 0.6 (3.4) |
| Keys lost in 100 openings after 0.35 s, and at worst | 8.7 (24.6) | 9.2 (25.7) | 3.7 (10.5) |
| Keys lost in 100 openings after 0.15 s, and at worst | 18.8 (53.7) | 12.1 (33.0) | 19.7 (60.8) |
| Between two keys, median | 173 ms | 352 ms | 108 ms |

With each of the five persons of the jobs 1.0 s comes within 10 s for 79 to 83% of the time.

<!-- end -->

  The keys lost are a calculation, not a count: a key counts if it falls between 30 and 67 ms after the pause was long enough, and at worst within 105 ms, by the times measured above. Neither set has the pointer's movement, so 0.5 s of it before each click is a guess. The copying group is a clinic's, and slow. This contains information from neuroQWERTY MIT-CSXPD, which is made available under the [ODC Attribution License](https://opendatacommons.org/licenses/by/1-0/) (Giancardo et al., doi 10.1038/srep34468), and from the KLiCKe corpus by Tian, Crossley and Van Waes, under the MIT licence.
- **Why 3 s and not 10 for the first wait:** 1.0 s does keep coming later, for about three in four of those who gave none in 3 s. But it isn't safe either, so the long wait buys little. Calculated as above, with 0.35 s for up to 10 s after it, writing and copying:

<!-- table.py first wait -->

| 1.0 s for up to | Wait on average | 9 in 10 within | Keys lost in 100 openings |
|---|---|---|---|
| 10 s | 4.2, 3.6 s | 9.4, 7.4 s | 4.4, 5.1 |
| 5 s | 3.3, 2.9 s | 6.1, 5.4 s | 5.5, 6.0 |
| 3 s | 2.6, 2.3 s | 4.6, 3.9 s | 6.3, 6.7 |
| 2 s | 2.2, 1.9 s | 3.8, 3.1 s | 6.9, 7.3 |

<!-- end -->

- **How often a key starts while an app has the front for a moment.** On Windows such a key nearly always goes into the agent's app, so the pause waited for before it decides how often that happens. The median person; in brackets, 1 in 20 people is worse than this. The time is counted from the moment the pause has just got that long, which is when a waiting agent gets the front, and a wait that is given up counts as 10 s:

<!-- table.py front lent -->

| | No key or click for | A key starts within 50 ms | 100 ms | 235 ms | The agent waits on average | It gives up at 10 s | People with enough such pauses |
|---|---|---|---|---|---|---|---|
| writing | 0.5 s | 11.9% (19.6) | 19.8% (29.3) | 35.1% (48.8) | 1.5 s (2.9) | 0% (6) | 499 |
| writing | 1 s | 4.6% (8.8) | 8.8% (14.7) | 18.4% (27.9) | 4.0 s (6.0) | 12% (34) | 498 |
| writing | 1.5 s | 2.8% (5.9) | 5.4% (10.5) | 11.5% (20.2) | 5.8 s (7.4) | 28% (55) | 492 |
| writing | 2 s | 2.0% (5.1) | 3.8% (8.6) | 8.5% (15.6) | 6.9 s (8.2) | 41% (65) | 488 |
| writing | 3 s | 0.5% (3.8) | 2.1% (6.4) | 5.4% (12.0) | 8.2 s (9.1) | 61% (79) | 452 |
| writing | 5 s | 0.8% of all pauses alike | 1.5% of all pauses alike | 2.8% (9.6) | 9.3 s (9.7) | 81% (91) | 345 |
| copying | 0.5 s | 10.4% (17.1) | 18.8% (30.2) | 38.1% (50.0) | 0.9 s (2.9) | 0% (6) | 56 |
| copying | 1 s | 6.3% (14.1) | 11.9% (20.1) | 24.9% (40.1) | 3.0 s (6.8) | 3% (46) | 56 |
| copying | 1.5 s | 4.0% (11.3) | 8.0% (18.5) | 19.8% (31.6) | 5.1 s (8.8) | 17% (77) | 52 |
| copying | 2 s | 3.2% (9.0) | 6.6% (15.3) | 17.4% (28.7) | 7.1 s (9.4) | 43% (88) | 43 |
| copying | 3 s | 2.3% (6.0) | 4.9% (10.7) | 9.8% (21.5) | 9.0 s (9.8) | 75% (97) | 23 |
| copying | 5 s | 2.2% of all pauses alike | 4.5% of all pauses alike | 9.0% of all pauses alike | 9.8 s (10.0) | 95% (99) | 8 |

<!-- end -->

  These people don't work in apps, where somebody may pause differently, and we don't know which way. What key it was isn't told, though a Return does more harm than a letter.
- **So our simulated person pauses as often as people do, and is too kind about when they go on.** People often stop for longer than 0.35 s inside a phrase and type on; ours never stop there for more than 0.26 s (`phrase` in `proof/witness/src/plan.rs`). What is measured with them after 0.35 s would look better than it is. Nor do the five persons of the jobs differ much from each other, as the first table says.
- **So the witness can also type as writers do** (`--writer 1` to `5`): five kinds, a hundred people in each, from those who pause least to those who pause most. What is kept is how often a gap of one class follows one of another, and the quarters of each class, for a kind as a whole; nobody's own timings, no text, no numbers of participants. Gaps drawn from that give 1.0 s within 3, 5 and 10 s about as often as those people's own do.
- **An open list can take a Copy, and then they paste the older text without noticing.** That is worse than a lost letter, which they see. No length of pause rules it out: in seed 43 on macOS 15 the list was opened 2.2 s into a pause, and they pressed Copy 19 ms after it had taken the keyboard. It counts as one key, the wrong paste later as its consequence, and results name lost copies apart from other keys. (The simulated person copies and never cuts. The 50 runs on each system were made before copies were named, so only this one is known.)
- **Everything slow comes before the wait for a pause,** the helper's start too, and the pause is looked at once more right before the press.
- **Their windows go back in this order:** the front app's top one by `AXRaise`; then the other apps' that belong under all of the front app's, from the lowest up; then, only if the front app has a second window, `activate` with all windows, which keeps their order; then the other apps' that belong in between. Any other app's window lands just under the top one, whatever it is asked. The front app's second window must not be raised by itself: it has the keyboard until the top one is raised again. A window between two of the front app's lower ones ends up over both. In order counts only when it held for 0.1 s, and if it isn't, the answer says so.
- **`NSApp.windows` lists windows AppKit keeps hidden.** Ordering all of them to the front brought out an empty one of 500 × 500, fully transparent, which Accessibility then listed like any other.

## Web pages in Chrome

Tried on one page of our own, in a Chrome with an empty profile behind another app. No real site yet.

- **Chrome shows no page until asked** through `AXEnhancedUserInterface`; the one Electron listens to does nothing. The page then takes about 2.3 s, once per run of Chrome. After that a read of 40 lines takes about 40 ms, controls out of view included.
- **Starting Chrome takes the front.** In its usual profile, used and then quit, with its windows coming back, or after a crash, it came forward in 24 of 24 starts, by `open -g` and by `NSWorkspace`, with `hides` set and without. Only one with an empty profile of its own stayed behind when started hidden, 5 of 5. One that is running behind, with two windows, came forward as well: 24 of 24, within 0.2 s, by the same four ways. With nothing done, 0 of 6.
- **When Chrome comes forward as it starts** (macOS 15, [run 52145268837](https://github.com/2witstudios/thirdhand/actions/runs/52145268837)). It does so itself: macOS's log has it asking for the front 1 ms after it orders its first window front. Started 16 times by the new hands (626a6ba), counted from when they were asked:

  | Its profile | Starts | Came forward after | macOS said it had finished starting after |
  |---|---|---|---|
  | used before | 5 | 0.50 to 0.64 s | 1.15 to 1.53 s |
  | new | 5 | 0.69 to 1.23 s | 0.78 to 1.27 s |
  | new, and the first start on that machine | 1 | 2.51 s | 3.19 s |
  | new, with nothing of Chrome in memory | 5 | 2.82 to 3.96 s | 3.24 to 4.05 s |

  Each time it came before that notice. A limit of 3 s missed 4 of the 16, and Chrome kept the front. So the limit has to hang on the notice.
- **The hands now watch an app they start until 0.5 s after that notice,** for 3 s at least and 60 s at most, and give the front back each time it takes it. Chrome came forward in 16 of 16 openings and was sent back in all 16; with the fixed 3 s it was 12 of 16. Three came after more than 3 s. Longest in front: 1.27 s. One came a second time, 0.29 s after the notice (macOS 15, 9b5c00a, [run 52157364535](https://github.com/2witstudios/thirdhand/actions/runs/52157364535)).
- **Asking for the front again and again brings it back no sooner.** Same run: somebody types while the hands start a Chrome with a used profile and nothing of it in memory, 5 openings each way. Seconds the person's app was without the front, and keys that never reached it, in all 5 together:

  | How the front was asked back | Median | Longest | Keys lost |
  |---|---|---|---|
  | once | 0.61 s | 1.38 s | 6 |
  | every 10 ms until it was back | 1.10 s | 1.91 s | 5 |
  | once, and after 100 ms every 10 ms through SkyLight | 0.52 s | 1.18 s | 3 |
  | every 10 ms through SkyLight | 1.39 s | 1.65 s | 2 |
  | Chrome started with `--no-startup-window`, its window opened after the notice; asked once | 0.37 s | 0.56 s | 4 |

  The used profile had only been opened with `--no-first-run`, which doesn't mark its first run as done, so “Welcome to Google Chrome” came up as well ([run 52163320470](https://github.com/2witstudios/thirdhand/actions/runs/52163320470)). The same goes for “used before” in the table above. For a profile past that, see the next table. Five each is too few to rank the ways or the keys. What holds in all 20 of the first four: the person's app was never back before Chrome had finished starting. Without a first window Chrome still came forward, 5 of 5, when its window opened.
- **Chrome's window alone in the person's pause loses fewer keys than all of Chrome's start in it, and isn't built** because of what may not come back (below). Starting takes seconds, and nobody rests that long. macOS 15, 20 openings of a page each way with the same 20 seeds: a used profile past its first run, nothing of Chrome in memory, a simulated person typing and resting in front. A pause is 1.0 s without a key. The two later ways start Chrome at once with `--no-startup-window` and open its window in the first pause after macOS said it had finished starting: “reopen” by asking the running Chrome again, “second start” by starting a second Chrome, which hands its request to the first and ends within 0.03 s. All three on one machine, [run 52172861270](https://github.com/2witstudios/thirdhand/actions/runs/52172861270):

  | | Chrome started in the pause | Reopen | Second start |
  |---|---|---|---|
  | Keys lost | 66, of them 46 in one opening | 8 | 12 |
  | Openings that lost a key | 15 of 20 | 8 of 20 | 11 of 20 |
  | Without the front, median (longest) | 0.38 s (9.57) | 0.25 s (0.37) | 0.19 s (0.44) |
  | Chrome first in front, after the pause was seen | 1.7 to 3.5 s | 0.2 to 0.8 s | 0.5 to 1.0 s |
  | Chrome came forward | once in 6, twice in 9, three times in 5 | once in 20 | once in 19, twice in 1 |
  | From the request to the page, median | 11.3 s | 8.4 s | 8.4 s |
  | Given back | 19 of 20 | 20 of 20 | 20 of 20 |

  8 against 12 keys is no clear difference at 20 openings. The first two ways were measured once before, on another machine: 25 against 7 keys, 9.8 against 7.4 s ([run 52163320470](https://github.com/2witstudios/thirdhand/actions/runs/52163320470)).
- **One key is what is left.** Of the 27 keys the two later ways lost in both runs, each was pressed between 0.12 s before Chrome was seen in front and the moment their window was back: they had begun to type again before Chrome's window opened. Nothing was lost later. So with a pause of 1.0 s and this typing, that is the floor. How often it happens depends on how long people rest, and here that is made up.
- **0.5 s after the notice is too short.** An ordinary start comes forward again after it, in 18 of 20 starts in one run and 14 of 20 in the other. In one opening Chrome came 0.41 s after the notice, the hands heard of it 0.78 s after, took it for the person's own choice, and Chrome kept the front: 9.6 s and 46 keys until the measurement ended.
- **What comes back from last time**, against the person's own start: two windows of two tabs, the first one pinned, and Chrome set to open a new tab, as it is unless changed. Each case twice, with the same result ([the same run](https://github.com/2witstudios/thirdhand/actions/runs/52172861270)):

  | Last time | Now | The person's start | Reopen | Second start |
  |---|---|---|---|---|
  | Quit | only opened | the pinned tab, a new tab | the same | the same |
  | Quit | a page | the pinned tab, a new tab, the page | **the page alone** | the pinned tab, the page |
  | Ended hard | only opened | “Restore pages?”; after a yes everything | the same | the same |
  | Ended hard | a page | “Restore pages?”; after a yes everything, and the page | **the page alone** | the same |

  So reopening is out: with a page to open it loses the pinned tab and the question after a crash. **“Continue where you left off” was never measured.** Written into the profile from outside, Chrome dropped it. Chosen on Chrome's settings page by a press of our hands, the page still showed it as off 1.5 s later ([run 52180005517](https://github.com/2witstudios/thirdhand/actions/runs/52180005517), once; why isn't known). People who chose it have the most to lose, so without that measurement the second start isn't built, and Chrome is started in the pause as before.
- **A press that Chrome says yes to may do nothing.** Chrome on macOS 15, a new one for each page opened, `AXPress` through the new hands, [run 52186480206](https://github.com/2witstudios/thirdhand/actions/runs/52186480206). What the page held was asked of the page itself. Pressed as soon as it was there, 3 s after that, and 4 s after it was opened by hands that had only just begun, 5 times each:

  | | Took |
  |---|---|
  | A plain radio | 15 of 15 |
  | A plain checkbox | 15 of 15 |
  | “Continue where you left off” on `chrome://settings/onStartup` | 0 of 15 |
  | A radio on our page, built the same way | 0 of 15 |

  Chrome answered all 60 with success. In the 30 that didn't take, no click on the control reached the page, and it was still off after 5 s. It made no difference when it was pressed, or whether Chrome was in front. So it is neither a page that isn't ready nor only Chrome's own pages. Both radios that refuse are a `div role="radio"` in a shadow root, and the group around them listens for the click. Taken apart since, in Chrome 159 on macOS 15 and 26 ([run 52188236780](https://github.com/2witstudios/thirdhand/actions/runs/52188236780), [run 52189515783](https://github.com/2witstudios/thirdhand/actions/runs/52189515783)): it takes both, a role on an element of the page's own in a shadow root, and a listener outside that root. Then a button, a tab, a checkbox and a radio all refuse. Without the shadow root all of them take the press, also with the listener on what is around them, and so does a real `<button>` inside the root. A hidden name, `tabindex=-1` and a control without words make no difference. Chrome leaves `AXPress` out of the actions it names for each one that refuses, so that can be asked before; and whatever does name it took it every time. Safari names it for all of them, and all took it. After a press a checkbox that refuses can say for a moment that it is on: in 8 of 20 presses, for 30 ms at most. So the state is to be read later than that.
- **The hands hear of the change late, and so do the apps.** In those 20, macOS told the hands 0.01 to 1.83 s (median 0.2 s) after `GetFrontProcess` first named Chrome, and the person's app at about the same time: in 19 of 20 within 0.05 s of the hands. Asking back at that earlier moment was not tried.
- **With an empty profile, started hidden, Chrome stayed behind** in 90 of 90 starts, unhidden afterwards or not, with another Chrome running or not. Started in view, it came forward 10 of 10 times. It isn't certain, though: in the proof's own openings it has come forward twice all the same, on macOS 15 ([run 52131349853](https://github.com/2witstudios/thirdhand/actions/runs/52131349853), [run 52210971584](https://github.com/2witstudios/thirdhand/actions/runs/52210971584)). The second has a trace: Chrome was in front 0.65 s after its start, 0.43 s before its page was ready, with nothing of thirdhand's at work and no app in front before it but `loginwindow`. Whether an app of the person's in front would have kept it back wasn't tried.
- **A rich text box shows a value it is given and doesn't tell its page.** The window looked right and the saved draft was empty. Key presses sent to Chrome do tell it, also from behind. Chrome drops them for emoji, so then the value is set and a space typed and taken back. Editors that keep their own copy of the text may still miss that [guess].
- **A page's drop-down lists only the chosen option until it is opened,** and its own lists call their options plain text.
- **What the page can see:** trusted mouse events at the middle of the control, no `navigator.webdriver`. No pointer movement beforehand, and no key presses for ordinary fields, as with a screen reader.
- **"Add for Review" wasn't asked about.** Now it is, as are buttons that upload, distribute, release, approve or activate.
- A model filled in the page and saved it, right 3 of 3: 10.4, 15.7 and 26.5 s, 5 to 8 turns. The three ran side by side.

### A menu item from behind: how often the time in front is enough

Run [52610958982](https://github.com/2witstudios/thirdhand/actions/runs/52610958982), 29 December 2026: "Edit > Select All" in Chrome from behind, with 0.3.0 (d00bbd39), main (8ae210c4) and the code that 0.3.1 gets (4d105577, made from d498e0f3) in turns on one machine, in blocks of five tries. macOS 26 ran out of time after 7 of 8 blocks.

| | 0.3.0 | main | for 0.3.1 |
|---|---|---|---|
| macOS 15, quiet page: done | 39 of 40 | 40 of 40 | 39 of 40 |
| macOS 15, busy page: done | 25 of 40 | 30 of 40 | 23 of 40 |
| macOS 26, quiet page: done | 34 of 35 | 28 of 35 | 31 of 35 |
| macOS 26, busy page: done | 31 of 35 | 28 of 35 | 27 of 35 |
| all | 129 of 150 | 126 of 150 | 120 of 150 |
| macOS 15, quiet: middle time in front of those done | 131 ms | 131 ms | **148 ms** |
| macOS 15, busy | 147 ms | 147 ms | 137 ms |
| macOS 26, quiet | 150 ms | 148 ms | 144 ms |
| macOS 26, busy | 164 ms | 158 ms | 172 ms |

- The bar, set before the run, was: against 0.3.0 at most one in ten fewer done, and at most 15 ms longer in the middle. **It was missed in two of eight numbers, both narrowly:** the time on a quiet page on macOS 15 (17 ms longer), and the count on a busy page on macOS 26 (4 fewer of 35). Neither can be told from chance: the 17 ms lie between 2 less and 35 more. The run wasn't repeated, as it would have changed nothing.
- In front the code for 0.3.1 takes 7 to 8 ms more: right before the press it looks whether a window for files has come. That look stays.
- In 450 tries no step was said to be done that the page didn't get, and none was refused that it did get.
- **Open, for after 0.3.1:** on a busy page 23 to 30 of 40 were done on macOS 15 in every version. Of the 130 to 170 ms in front, reading and pressing take about 30 on macOS 15 and 50 on 26. The rest is mostly waiting for the front, so that is where to look, and not in the 7 ms.
- An earlier comparison of two runs on different machines had shown 40 to 50 ms more for the same item. In turns on one machine they weren't there.

## What browsers say a page's address is

Measured on 2026-12-27 on hosted machines, on pages of our own at `localhost` (site A) and `127.0.0.1` (site B): Chrome, Edge and Firefox on Windows Server 2025 and on macOS 26 ([run 52169725387](https://github.com/2witstudios/thirdhand/actions/runs/52169725387)), and Safari there. Unless it says otherwise, a browser says the same on both. The address is what the browser itself keeps for accessibility: the document's value on Windows, the web area's `AXURL` on a Mac. `proof/addresses` asks again.

| What is shown | Chrome and Edge | Firefox | Safari |
|---|---|---|---|
| a host with a dot at its end | kept: `http://localhost.:…/plain` | the same | the same |
| a page's source (view-source) | **the page's plain `http://` address**; only the address bar says `view-source:` | `view-source:http://…` | not tried: it needs the menu for developers |
| a blob page | `blob:http://localhost:…/…` | **empty** | `blob:http://localhost:…/…` |
| a page of `data:` | `data:text/html,…` | not opened when handed over at the start, on either | `data:text/html,…` |
| a frame of `data:` | `data:text/html,…` | empty | `data:text/html,…` |
| a `filesystem:` page or frame | never there: the browser refuses to show it | not tried | not tried |
| reader view | Edge: `read://http_localhost_…/?url=…`, twice, one in the other, on Windows; on a Mac its menu had no such item. Chrome: not tried | `about:reader?url=…` | `safari-reader://localhost:…/article` |
| developer tools beside the page | a second document, `devtools://devtools/…`, listed before the page's own. Neither is inside the other | Windows: two more documents with an empty address. Mac: `about:devtools-toolbox`, and in it `chrome://devtools/…` | not tried |
| a frame at `about:blank`: empty from the start, written by A, or sent there and written by B | `about:blank` for all three | the same | the same, except that Safari didn't let B write in it |
| `about:srcdoc` | `about:srcdoc` | the same | the same |
| a frame of another site | that site's address | the same | the same |
| `prompt()` | a field outside every page, in a window named "localhost:… says". **Its name is the page's own text** | Windows: a field outside every page, with the same name. Mac: a field with that name in a second document, `chrome://global/content/commonDialog.xhtml` | a field outside every page, **without a name**; the page's text stands in a field of its own beside it |

- **On Windows, Chrome and Edge have every frame twice:** a document with an empty address and the frame's title, and in it the document with the address. On a Mac there is only the second. Taken as a page of its own, the empty one would make any page with a frame one that can't be told.
- **`about:blank` doesn't say whose it is.** B's text and field in a frame that B had sent there looked just like A's.
- **While a `prompt()` is open on Windows, Chrome and Edge show no page at all;** it was there until then. On a Mac those two still show it, as Firefox does on both; Safari doesn't.
- **While a page redirects from A to B, the record keeps A's address together with A's content** until B's page is there, and then changes both. In Chrome on Windows the title and the address bar were already B's 76 ms before the record; in Edge the record had no page for 119 ms. So the address and the control have to come from the same read.
- **Firefox on Windows keeps a second document, `about:newtab`, beside the page,** though no such tab is shown.
- **A page can be missing from the record for seconds.** Of 43 pages opened on the Mac, two still had no document when we stopped looking, some seconds after the start: Edge's with the dot, which gave nothing at all, and Safari's very first, which gave the address bar only. Nothing there means not known yet.

Open: file uploads, frames, real sites, apps that show nothing to accessibility, real third-party apps, other models on the hard jobs, hostile text, and the same jobs with other tools.
