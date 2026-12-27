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
- **When to open: after 0.7 s without a key.** From a published model of pauses in typing (Roeser, De Maeyer, Leijten and Van Waes, "Modelling typing disfluencies using Bayesian mixture models", doi 10.1007/s11145-021-10203-z; the numbers for copied words, their σ read as that of the logarithm). For a list open 30 ms it gives these keys lost in 50 openings: 5.2 after 0.3 s, 3.0 after 0.5, 2.6 after 0.7, 2.1 after 1.0 and 1.7 after 1.5. From 0.7 s on, waiting longer saves less than one key in 50. At 50 ms open, that point is 1.0 s.
- **A pointer on its way is a click to come.** Counting only keys and buttons, one of 20 openings came just as the simulated person's hand moved to a click. The app's window was over theirs, and the click went into it and brought the app to the front. So movement counts as well, and an opening is broken off when the pointer moves before the list is read.
- **If we die while a list is open, it stays open.** So a second process watches from before the opening, and shuts it. Killed at each moment, SwiftUI's list was shut, their windows were in order and all typing arrived.
- **Only an app's own `AXRaise` puts its windows back in order,** the front app's first.

## Web pages in Chrome

Tried on one page of our own, in a Chrome with an empty profile behind another app. No real site yet.

- **Chrome shows no page until asked** through `AXEnhancedUserInterface`; the one Electron listens to does nothing. The page then takes about 2.3 s, once per run of Chrome. After that a read of 40 lines takes about 40 ms, controls out of view included.
- **A rich text box shows a value it is given and doesn't tell its page.** The window looked right and the saved draft was empty. Key presses sent to Chrome do tell it, also from behind. Chrome drops them for emoji, so then the value is set and a space typed and taken back. Editors that keep their own copy of the text may still miss that [guess].
- **A page's drop-down lists only the chosen option until it is opened,** and its own lists call their options plain text.
- **What the page can see:** trusted mouse events at the middle of the control, no `navigator.webdriver`. No pointer movement beforehand, and no key presses for ordinary fields, as with a screen reader.
- **"Add for Review" wasn't asked about.** Now it is, as are buttons that upload, distribute, release, approve or activate.
- A model filled in the page and saved it, right 3 of 3: 10.4, 15.7 and 26.5 s, 5 to 8 turns. The three ran side by side.

Open: file uploads, frames, real sites, apps that show nothing to accessibility, real third-party apps, other models on the hard jobs, hostile text, and the same jobs with other tools.
