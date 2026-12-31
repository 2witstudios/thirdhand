# What the Mac hands have to handle

Each with where it was seen. A guess says so.

## A question from macOS is open

Seen on hosted macOS 26.7.3 (run 52047027691): "Allow Python to find devices on local networks?" came up by itself, and nobody answered.

- `UserNotificationCenter` was the front process, though the menu bar showed another app.
- Setting `AXFrontmost` had no effect: 24 of 24 steps that needed the front failed. Steps from behind went on as usual.

What the hands will do:

1. On `Front`, look first whether such a question is open. If so, answer at once with `Cannot`, in our own words: "macOS is asking the person something, and nothing can come forward until they answer. Tell them." The engine puts those words in the receipt as they are.
2. Take it as open if the process in front is one that asks for macOS, or `CoreServicesUIAgent` has the keyboard.
3. Never read or answer it. Programs that ask for macOS are `OffLimits`, because an answer there can give an agent rights the person didn't.

Which programs ask: `UserNotificationCenter`, `SecurityAgent` for a password, and `CoreServicesUIAgent` for an app that was downloaded [each seen, see below].

## Who is in front

Measured on hosted macOS 15 and 26 (runs 52052570293 and 52053460920, branch `pu/mac-front-spike`).

- **The record** follows `didActivateApplicationNotification`. It came 3 to 5 ms (median) after the request, 15 ms at most, and none was missed. Hiding, quitting and killing the app in front are reported too. On a quit or kill, `didDeactivate…` names no process (-1) and comes after the new app's notice, so the record never uses it.
- **It needs a main run loop that turns.** With the main thread busy for 1 s, the notice came 1 s late and `frontmostApplication` was wrong all that time. Nothing slow runs on the main thread.
- **Ask macOS to bring an app forward, never the app, and ask as an app.** `NSRunningApplication.activate` from a program that is itself an app (`NSApplication`) brought every hanging app forward, 32 of 32: 30 within 42 ms, the others after 85 and 299 ms. The front could be given back and stayed there after the app woke (run 52054598212). Two ways end in theft, because the app takes the front when it wakes, even if another was asked for since:
  - `activate` from a bare process: 4 of 4 with a stopped app (run 52054939310). The same stage as an app: none of 8 (run 52055321044).
  - `AXFrontmost`: 10 of 10. It waits for the app and gives up.
- **Going back is quick**, also from an app that hangs: 10 ms at most (20 tries), and 26 ms on the stage with the waiting (40 tries).
- **Open: on macOS 26 going back can take longer than the 350 ms that the contract allows.** Twice in one run on the stage (run
  52184939137): once theirs wasn't back after 381 ms, and once it took 361 ms. In nine full runs, with about 500 returns on macOS 15 and
  26 together, there was no other. In the first the trace shows no second request before the test gave up, though that is due after
  100 ms: either the call for the first one came back late or the thread wasn't run, and which isn't known. In the second the main
  thread was busy. Such a failure now says when each request was made.
- **When the app in front ends, macOS picks the next one**, and once that wasn't the one that was there before.
- **Judge by the record, not by the answer.** `AXFrontmost` on a hidden app answered 0 and did nothing.
- **The app in front isn't always the one that gets the keys.** Spotlight, or a panel that doesn't activate its app, isn't in the record. The system-wide `AXFocusedApplication` names it, in under 1 ms mostly (10 ms at most seen). It has no event, so it is asked just before keys are sent. An error means "not known", and then nothing is typed. For about 0.1 s after a hanging app gave up the front, it wasn't right yet.

- **A hidden app comes forward with `activate`** and is shown again (12 of 12).
- **Finder without a window**, on macOS 26, judged by the window server (run 52054247279): `AXFrontmost` 0 of 10, though it says success; `activate` 10 of 10, in 60 ms at most; SkyLight's `_SLPSSetFrontProcessWithOptions` without windows 10 of 10, in 25 ms at most. Others saw `activate` fail there on macOS 27.2, for which there are no hosted Macs. So the front goes back by `activate`; if no report came within 100 ms, the system is read afresh, and then SkyLight is asked. If that doesn't help either, the receipt says so.
- **An app may come forward by itself when it is opened from behind**, whichever way it is opened. The two setups disagree about TextEdit, and which difference decides it isn't known:

| macOS 26, TextEdit not running | Came forward |
|---|---|
| Finder in front, asked by a background app that macOS itself had started. `open -g` with a file | 12 of 12, after 182 to 780 ms (runs 52053083953 and 52054247279) |
| the same, `open -g` without a file | 6 of 6, after 158 to 205 ms (run 52054247279) |
| the same, `NSWorkspace` told not to activate, with a file | 6 of 6, after 330 to 780 ms (run 52053083953) |
| Our own test app in front, asked by a bare program. `open -g -j` and `NSWorkspace`, each with a file and without | 0 of 4, watched for 2.5 s (run 52054598212) |

  On macOS 15, in the second setup, it stayed behind too (0 of 6). The hands plan for the worse case, and `Start` is tested with Finder in front.

A Chrome that a person has set up came forward every time it was started, also when asked to stay hidden (24 of 24, proof
lane). So starting it has to count as taking the front. The hands give the front back once, but don't ask for leave yet.

**An app being started is ours until macOS says that it has finished, and 1.5 s more**, but for at least 3 s and at most 60 s.
Started 16 times on macOS 15 (proof lane, run 52145268837), Chrome came after 0.5 to 4 s, each time 0.04 to 1.02 s before that
notice; it orders its first window front itself. Four of five cold starts came after more than 3 s, which was the limit once, and
kept the front. With this rule all of 16 went back, 1.27 s in front at the longest (run 52157364535). A Chrome with a profile
that had been used came forward again after the notice in 18 of 20 starts (run 52163320470). The limit was 0.5 s then, and that failed once
in 60 openings (run 52172861270): Chrome came for the third time 0.41 s after the notice, the hands heard of it 0.78 s after, and it kept the front for
9.4 s and 46 keys. So the late report has to fit in too. The 1.5 s are twice that [guess]; with `THIRDHAND_TRACE` the hands say it of every app they start. Until the notice
macOS puts no other app in front, however often and whichever way it is asked (0 of 20, the same run). A Chrome that runs
without a window came 0.56 to 1.08 s after the notice, as a file opened in it, 0.1 s after the notice (5 of 5). That is within the 3 s that
such a call has of its own. The front is back 0.05 to 1.05 s after Chrome came, mostly just after the notice, so macOS seems to put the change off until then [guess].
It goes back each time the app comes in that time, not only once. It is over early when the person calls the app, when the app ends and
when macOS says that it didn't start. A click in the window of an app that starts calls it, if the window had been there for 0.4 s
(up to 0.5 s by how often is looked): one that came up under their pointer just before isn't what they meant, and the app goes back. That
window comes up at any time, also after the notice (macOS 15 and 26, run 52181220417), so the hands look at which windows there are every 0.1 s for as long as the
app counts as started by them. Three weak places, all from reading the code: a Command-Tab to the starting app that the hands
missed looks like the app's own doing and is taken back; so is an app that they call by Return in Spotlight or another launcher, since thirdhand
listens to no key, and the 1.5 s make that a second longer than it was;
and New Window, chosen in the menu of an app that runs without one, counts only for the 0.5 s of any other step, so an app that takes longer
to open it would keep the front [not tried].

**An app that came by our doing and stays is asked back again**, 0.1, 0.4, 1, 2.2 and 4.6 s after the first request, the other
way (SkyLight). On macOS 15 one kept the front for 10 s after a single request (run 52157249970); why isn't known yet. It stops as soon
as another app comes, the front is lent anew, or the person goes on in the app that is there: a click, or a key after they
had paused for 1 s, each once it had been there for 0.4 s [guess]. While the main thread is busy nothing is asked, since they
may have gone elsewhere. Whoever just goes on typing still means their own app.

Apple calls `activate` a request that macOS may refuse, so its report decides. Open: how often it refuses while a person works in another app; nobody is at a hosted Mac.

## What macOS announces

For the record of the desk (HAND-2.7). Measured on hosted macOS 15 and 26 (runs 52054598212, 52055247354 and 52055558745), mostly once or twice each. A list of the windows on screen, read every few milliseconds, says when something could be seen.

| What happens | What announces it | When |
|---|---|---|
| A window, an alert, a sheet or a file dialog opens in an app | Accessibility, if we listen on that app: `AXWindowCreated` or `AXSheetCreated`, and `AXFocusedWindowChanged` | mostly 3 to 40 ms **before** it can be seen; up to 10 ms after for an alert, up to 117 ms for a file dialog |
| It closes | `AXFocusedWindowChanged` on what is left | about the same time |
| macOS asks something in a window of its own (`UserNotificationCenter`) | an ordinary activation notification for that program | 31 to 148 ms before it can be seen (6 times) |
| It asks for a password (`SecurityAgent`) | the same | 58 to 201 ms before (6 times) |
| It warns about a downloaded app (`CoreServicesUIAgent`) | **no notification**, though it takes the keyboard. Only the system-wide `AXFocusedApplication` shows it, and has to be asked | 7 ms before, twice |
| A second question of the same kind while one is open | nothing seen | |
| The question is answered | an activation notification for the app that was there before; macOS puts it back by itself | within 100 ms |
| The screen is locked | an activation notification for `loginwindow` | macOS 15: 52 and 68 ms after the keys. `com.apple.screenIsLocked`, which Apple doesn't document, came only after 1.2 and 1.6 s |
| The same, asked of the session (`CGSessionCopyCurrentDictionary`) | `CGSSessionScreenIsLocked`, which Apple doesn't document either, is there | 67 ms after the call to lock on macOS 15 and 123 ms on 26, once each (run 52172868782) |
| The app in front is quit and no other comes | macOS 15: an activation notification for `loginwindow`, as in a lock. macOS 26: one for Finder | 20 to 33 ms (5 of 5), 50 to 89 ms (4 of 5, once 1.8 s) |
| It is unlocked | an activation notification for the app in front, and `com.apple.screenIsUnlocked` | together, seen once (macOS 26) |
| The display sleeps, wakes | `screensDidSleepNotification`, `screensDidWakeNotification` | 122 and 190 ms after the command to sleep |

- On macOS 26 the display's sleep also locked the screen: `loginwindow` came 0.8 s after the notice about the sleep.
- So `loginwindow` in front doesn't mean that the screen is locked; only the session says that, and in the first 67 to 123 ms of a lock it doesn't yet. On macOS 26 `loginwindow` came 0.8 s later than the session said so. Without a lock the name isn't there at all. Mostly the answer takes under 5 ms, and at worst it took 44 ms, or 184 ms during a lock (asked every 2 ms).
- For a moment AppKit can know nothing of an app that runs, asked by its process number from another thread than the main one: once in 140 times that an app was opened, 0.4 s after it began and for at least 4 ms, while the system still had the process (macOS 15, run 52177389012). An agent then heard that the app is no longer running. So the system's own list of processes tells whether it is there, except for the record of the front: an app that quits can be gone from AppKit while its process still runs, and whoever comes in front then comes because it ended. Why AppKit does that isn't known.
- While the screen is locked no app has a window for Accessibility: a form of ours, Chrome and Safari gave nothing in 10 of 10 looks each on macOS 15 and 26 (run 52386193527), after 6 to 12 ms. So the agent hears that the Mac is locked, as an error, and not that the app has no window. While calls run a thread asks the session every 100 ms, and the engine only reads what it said: asked there, the session could hold up the person's stop by 184 ms. That answer can be a moment old, so each step asks the session itself, right before anything is sent. Only the 67 to 123 ms are left then in which the session doesn't say it yet. What was found before the lock can't be pressed or read behind it anyway (AXError -25202 on both, runs 52403041824 and 52403153101).
- In that run macOS 15 counted as locked as soon as the display slept, and no longer once it woke, without a password. macOS 26 didn't lock there, unlike in the earlier run above. When a Mac asks for the password is a setting, and these machines' wasn't looked at.
- The menu bar's app stays the old one during a question and a lock. It is no sign of either.
- Not measured: the question whether to shut down and the Force Quit window, which may also belong to `loginwindow` [from memory]. Starting an app isn't refused while they are open, and if it comes forward, the person's app is put over them. Also not measured: a lock by keys on macOS 26 (the keys sent didn't lock it), another user's session, and how much of this a person at the computer changes.

## What reading costs

A window with 60 rows of four cells, 10 of them in view: 557 things in SwiftUI, each copy of the app read once in a
fresh state. Medians of 12 copies (run 52057139696) and 8 copies (run 52059491608).

| | macOS 15 | macOS 26 |
|---|---|---|
| Ten things about a cell or a text in view, in one question | 0.1 ms | 0.1 ms |
| The same about one out of view | 1.3 ms | 2.1 to 2.2 ms |
| The whole window, one thing after another | 621 ms | 745 ms |
| Each row in one question (`AXUIElementCopyHierarchy`) | 237 ms | 228 ms |
| The whole window in one question | 143 ms | 130 ms |

- A text out of view costs as much for one attribute as for ten, and the second time as much as the first. So asking for
  less doesn't help, and the guess is that SwiftUI builds it anew for each question.
- What is in view is read first. Rows out of view follow, each in one question, as far as the time goes; the view says
  how many are missing or as they were. The whole window in one question would be faster still, but it can't be ended
  halfway, and a long table would keep the app busy meanwhile.
- `AXUIElementCopyHierarchy` is in no header. Where it is missing or leaves something out, each thing is asked for itself.

The same for windows with nothing out of view, 12 reads each (run 52065890289). Medians:

| | macOS 15, each thing / one question | macOS 26 |
|---|---|---|
| The testing page in Chrome, 67 things | 10.5 / 6.2 ms | 7.7 / 3.9 ms |
| A long page, 3541 things | 417 / 218 ms | 334 / 144 ms |
| A form in AppKit, 14 things | 1.3 / 1.2 ms | 1.8 / 1.9 ms |

- Its options for depth and for the length of lists did nothing: every way gave all 3541. So a window is read this way
  only if it had at most 1500 things and no rows out of view the last time. The first read of a window asks each thing.
- Chrome doesn't say of a text field that it is of no special sort; that is just left out, also when reasons are asked
  for. Such a field is asked by itself, since it could be one for a password.

The finished reader against the prototype, taking turns on the same machine, medians. The same reader twice: attempt 3 of
run 52079428438 (version 60793fd), then attempt 4 (5585144, which only adds measuring points).

| Prototype → now | macOS 15 | macOS 26 |
|---|---|---|
| The testing page in Chrome | 12.3 → 8.8 ms, 11.9 → 7.4 ms | 11.1 → 7.1 ms, 14.9 → 8.5 ms |
| A long page | 128 → 70 ms, 112 → 66 ms | 167 → 88 ms, 130 → 66 ms |
| A form in AppKit | 3.0 → 3.3 ms, 1.9 → 2.1 ms | 2.3 → 2.6 ms, 2.5 → 3.2 ms |
| The list of 60 rows, first read | 629 → 311 ms, 334 → 194 ms | 917 → 289 ms, 939 → 325 ms |
| The same, second read | 665 → 181 ms, 392 → 110 ms | 1160 → 194 ms, 1185 → 218 ms |

On the testing page that is 28% and 38% on macOS 15, 36% and 43% on 26: a third, with little to spare on 15. The small
form is 0.2 to 0.7 ms slower. Of the page's 37 lines the hands tell 36: the option that a shut list shows is left out on
purpose. Links aren't asked for their addresses yet, which will cost something on pages.

Of a read of the testing page about 5 ms on macOS 15 and 7 ms on 26 pass until Chrome has answered the two large
questions, and under 1 ms goes into making sense of it (attempt 4). So only asking for less can make it faster.

- The big question goes out together with the first one, so that the app needn't wait for us in between.
- What is asked for by itself, and what is in a row, is asked for everything at once. SwiftUI makes what is out of view
  anew for each question, so asking for one thing more afterwards finds nothing (run 52085436978).

**The first read of an app just started** is among them: "the list of 60 rows, first read" has a new copy of the app for
each reader, up to 14 pairs, read half a second after it opened. In attempt 4 the hands took 42% less time than the
prototype on macOS 15 and 65% less on 26.

**What a read leaves behind.** 336 bytes each, in a thread that goes on: the object by which macOS says whether an app
still runs is let go only when the thread ends, or when a pool around the call does (run 52103990488, macOS 26). Alone,
no other part of a read left anything. So every call into the hands has such a pool. The tests read a form 4000 times, a list
60 times and a page 1500 times, and fail if a read leaves a few bytes. The heap goes up and down with the list, since
SwiftUI makes most of it anew for each read: 212 things, whose numbers are forgotten every 30 reads. Over 390 reads it
came back to the same 1404 KB each time on macOS 26, and to 1452 to 1472 KB on 15 (run 52106499755).

**On macOS 15 `malloc` counts wrongly, and nothing is lost.** Its own count of the bytes in use (`malloc_zone_statistics`) grew by 100
to 440 bytes for each read of a page in a browser, and in one run by 204 for each of the form (run 52186852928). 20,000 reads of the form in each
of six processes (run 52188111303): the count grew by 5.3, 2.4 and 0.4 MB in three, and by about 0.1 MB in the others. In all six the blocks that `heap`
found stayed the same from the 2000th read on, 1200 to 1224 KB, and what macOS counts as the process's memory stayed between 6,100 and 6,400 KB. The count that grows is
that of one zone (`MallocHelperZone`): it said 250,000 blocks at the end, where `heap` found 10,900 in all zones. So the
tests go by `heap`'s blocks and by the process's memory, and have no exception for macOS 15.
Chrome and Safari, 750 and then 1500 reads of a page each (run 52189440623): 0 bytes a read in blocks on macOS 15 and 26. The process's memory
stayed the same but for Chrome on 15, where it grew by 464 KB in the first 750 reads and by 80 KB in the next 1500. No block of ours
is behind that, so it is taken for what `malloc` keeps for itself [guess]. In run 52204184298 it was 128 KB in some 900 reads, about 150 bytes a
read. **It isn't known whether it levels off.** If it didn't, 100,000 reads would come to about 15 MB.

**What counts as a loss** is the middle one of the steps between eight looks. What is lost each time is in every step; a table that
grows makes one or two large ones. A rule that left out only the largest step missed 16 bytes lost on purpose each time twice,
because the first step, 50 and 71 KB, hid it (macOS 15, run 52199672170, and macOS 26, run 52198864957). That step was the test's own: from the
second look on it still held the text of the look before. Keeping the text of every look made 64 to 96 KB a look (run 52202631041). Now nothing is
kept but the first, in room that is there beforehand, and the test begins with looks alone, which may add nothing. The limit is half of the smallest block for each time, and 1 KB a look at least.
In 69 series of ten looks from six runs on 15 and 26, any 7 or 8 looks in a row tell the 10 with a loss from the 59 without. 16 bytes lost each
time are found from 64 times a look on; in the list, with 6 reads a look, it takes 171.

**What the test costs.** It took 113 to 197 s in each of the nine runs it passed, on both systems; only those that failed at its first part were over in
15 and 21 s. `heap` alone takes 2 to 3 s a call, whatever there is to count, and was called 44 times. Now it is 40 times at most, and all
measurements of a program share one end, 45 s before the step's own. One with fewer than 7 looks by then is "too slow to tell". The run names it on its
page; it fails if there are two, or if the looks alone or the loss on purpose is one.

## Pages that are still loading

- **The browser's own word:** Chrome's and WebKit's pages say `AXLoaded`, asked in the same question as what is in them. In
  their source Chrome's waits for pictures and the like too, and WebKit's only for the end of the page's own text.
- **Chrome on macOS 26** (run 52108948710), a page sent in halves, in a new tab: from 1.1 s to 2.3 s the window had no page at
  all, then the first half and "loading", the second at 4.4 s and still "loading", and done at 7.4 s, when a picture had failed.
- **A new tab:** so a window of Chrome's or Electron's that shows no page is still loading too, for 10 s at most: the page of a
  tab may have crashed. Not yet tried on a hosted Mac.
- **Safari** has no page either for a moment before a new one comes: 0.6 s after it was asked for one, on macOS 26 (run
  52125777032). Its window has the button `ReloadButton` then, and none on the start page. So a window without a page counts as
  loading only if it has that button, whatever language Safari speaks.
- **After 10 s without a page** it no longer counts as loading, and `View.pageless` says that a page is missing, for as long as
  it is. After a click on a link Electron showed a window without its page in 8 of 10 tries on macOS 15 and 9 of 10 on 26,
  Chrome in 8 of 10 on 15 and none on 26 (HAND-ISSUE.20), and nothing was said of it. Why the page goes isn't known yet. Every window of
  Chrome's and Electron's counts by itself, dialogs aside, so one that never holds a page, such as Chrome's Task Manager,
  is told with that sentence too. Steps in the app's other windows are judged as ever, except in a browser, where every
  window is read for each step (`docs/contract.md`).

## A text that the app hasn't been handed

A text is set in a field from behind, and nothing leaves the field afterwards. Many of AppKit's fields hand their text to the app only
once editing ends, so the app can save what stood there before although the field shows the new text.

- On macOS 26, with a press on Save after it, the old text was saved in 48 of 48 tries: 16 each with a delegate that is told of the end of
  editing, with an action at that end, and with a Cocoa binding (run 52816986470). It made no difference whether the window had been in
  front, or whether the press was in the same call. SwiftUI's `TextField` with a number and a format saved the new one 16 of 16 times.
  On macOS 15 the old text was saved in 48 of 48 too (run 52825667906); SwiftUI's wasn't tried there.
- So whoever set a field outside of a page hears once in the answer that the app may still go by what stood there before
  (`What::LeaveUnheard`, `docs/contract.md`), and to look at what was saved. It is said of fields too that need no leaving,
  such as a browser's address field or a large text field: nothing tells them apart from outside. `tests/mac/saved` tries it, and that without that line nobody hears of it.
- Not measured, and not said: a field in a page, and a value that isn't a text, such as a slider's.

## Letters while Command or Control is held

Many keyboards have other letters while Command is held, and an app goes by those. So the key for a letter with Command is looked up
with Command held. Until then `press cmd+k` was judged as Command-K and could be Command-V to the app.

- Of the 264 layouts of macOS 27.2, 113 write something other than V with the key that is Command-V: K on "Dvorak - QWERTY ⌘", М on
  the Russian one. On 160 some key was heard as another one than was judged. Looked up this way, there is none.
- The other way round, 122 have no V of their own, so Command-V couldn't be pressed there at all. Now it can.
- **With Control** an app can go by the letter, which is looked up in the same way, or by the Control character that the key writes.
  Which apps go by which isn't known. On 12 layouts a letter's key writes another one's Control character: Y and Z are swapped on
  Polish - QWERTZ, Croatian - QWERTZ, Slovenian - QWERTZ, Slovak - QWERTY and Albanian, W and Z on Italian, A and S on Hebrew - PC, A and Q on
  Tifinagh; J is Return on Estonian and Finnish, Z is Control-Y and Y is Control-\ on Czech - QWERTY, W is Control-] on Turkish F.
  Such a key isn't pressed with Control: "this keyboard has no such key". Nor is a sign whose key writes a letter's, as on six layouts.
- Where a key writes no Control character it is pressed: nine layouts have none at all, such as Lithuanian and Yiddish, and a few lack
  one to seven of them.
- Signs share the other five Control characters differently on each keyboard, Escape among them. That isn't looked at.
- Shift that is held besides isn't looked at, and needn't be: on none of the 264 does it turn a key's Control character into another
  letter's.
- **On every keyboard** Control-M writes the character of Return, Control-C that of Enter, Control-I Tab and Control-[ Escape. An app
  that goes by the character could take `press ctrl+c` for Enter. Not measured; the guard judges them as Control with that letter.
- What isn't there while Command is held, such as М, isn't pressed: "this keyboard has no such key". On 4 of them that is so for
  Command-Plus.

Read from the layouts by a program that presses nothing. That an app goes by them wasn't tried on such a layout.

## Pages that aren't drawn

- **Chrome goes on telling a page as it last was** while its window is covered or minimised or the display is off, and says nothing of
  that. With a page whose script was busy just as it was seen again, the first look was old in 80 of 80 and a button that had become another
  one was pressed in 160 of 160 (macOS 15 and 26, run 52437220106); with an idle page that stayed covered, in 4 of 4 and 8 of 8.
- **So such a page isn't told and nothing in it is used**, and the agent hears why (`src/drawn.rs`). It counts as drawn if a piece of its
  window of 20 points each way can be seen on a display that is on, between all the windows in front of it. A window that is clear counts as
  one that covers: macOS doesn't say what can be seen through it. It is asked before and after each read, and again right before a step. A
  window that others cover wholly stays out of reach until a piece of it is in sight, also with a `front` step: the front is back with the
  person within moments, their window lies over it again, and the page never gets its 3 seconds (32 ms on macOS 15, run 52497360901). If all
  windows of the app are minimised, a `front` step takes one out of the Dock, and the receipt says so. It brings the app and not a certain
  window, so of two windows of one browser the covered one stays covered.
- **Which engine it is** says the page and no list of browsers. Only WebKit's web areas answer `AXPreventKeyboardDOMEventDispatch`, and only
  Chromium's elements `ChromeAXNodeId`.
- **Only what was tried goes on**, by engine and by case: a page in sight of Chromium's (Electron's apps too), and one in sight in Safari.
  Any other page isn't told: Firefox's, one of WebKit's in another app, and Safari's while it is hidden. The app's own controls beside such a
  page, and a browser's own bar, are told and used as ever.
- **Just back in sight:** a page counts as in sight only once it has been in sight for 3 seconds without a break: its window, and its tab in
  that window (`src/sight.rs`). thirdhand waits that out itself and then looks anew, before a look and before a step, and after `front`. If
  it can't tell since when, the 3 seconds begin then. So does another page in the same tab, as a browser can have kept it from before (Back,
  Forward) and shows it as it was. It doesn't if it came within 2 s after the agent's own click, Return or address in that window, the
  person has touched nothing from 2 s before it on, and it is none of the last 500 pages that thirdhand saw. Nor does a reload. So a page that
  the person had open and no agent has read isn't waited for if the agent goes back to it by a button in the page (from the code, not
  measured). The time was chosen by Chrome's busy scripts that were tried, of 2 s at most, and isn't measured for Safari. Until it is over a
  read says that there is no answer yet, and the engine asks again, so the person's stop works. While the front is lent for a moment there is no time to wait, and such a page isn't told.
  - **What is a break** is looked at every 250 ms until nobody has asked for 60 s, so a page that stays in sight is waited for once: the
    window covered or minimised, the display off, the Mac locked or asleep, another tab. Chrome goes on drawing until it has been covered for 1 s, by
    its source. A screen saver counts as a window over all of the screen, and that isn't measured.
  - **A page in Safari whose script is often busy** counts as a break too, though it stays in sight: a browser that says for 0.8 s neither which
    tab nor which page it shows isn't known any more. Safari's page doesn't answer while it is busy, and it is asked first, so its tab has no
    time left to. Busy for 1.5 of every 4 s it was told in 7 of 30 looks on macOS 15 and 3 of 30 on 26 (run 52470313425), and in 29 of 30 on
    each without that question. Chrome answers all the while: 29 of 30.
  - **After such a silence** the 3 seconds count from the first read that says again which page is there. Until that read nobody knows, so a
    window isn't waited for before it. It was once, and then the read began the 3 seconds anew: a page that Safari was silent about for 1.5 s
    while it was new was still not told 8 s after it had come (macOS 26, run 52635853106).
  - **Another tab** is a break also if the person left the shown one and came back between two looks. The browser is asked whether the tab is
    still selected. A window that shows no tabs can't be asked, as in full screen without its bar. There another page begins them anew, also after
    a link, and one that was left and came back between two looks isn't noticed. That is read from the code and has no row on a Mac.
- **Not mended by this:** a script that is busy for longer than 3 seconds after the page is back. The page can still be old then, and nothing
  says so. Nor is a frame of another website that is scrolled out of view, which by Chromium's source sends no changes until it is near the
  view again.

## Dialogs

A sheet, a popover (`AXPopover`) and what a page itself calls a dialog (`role=dialog`, `role=alertdialog`) are told as
dialogs, also without a name: "Trash" in a popover "Move to" moves something there, and in a list of folders it only shows
them. A page can draw such a box without calling it one, and then nobody can tell it from the rest of the page.

## Links, and what an app couldn't say

- **Links:** the address is asked together with everything else about a thing. Only whose page it leads to goes on, never the
  address. An app that gives a link no address says so, and then the link has none. If it can't answer, the website can't
  be told.
- **Left out without a word:** a text without words, a link or a page without an address, where the answer about the whole
  window has no reason either, is asked again by itself. Then the app has to say which it is.
- **What couldn't be read is said**, as a text without words: a text or heading whose words it couldn't give, something
  that didn't answer at all, and what is in something that couldn't say what it has. A name that couldn't be read stays
  empty: neither its description nor the words in it take its place. An empty text isn't told.
- What is more than 60 deep, or comes after 4000 things, is left out, and the view says that it is cut.
- **Not said:** that a field's value couldn't be read. The contract has no way to say it, and it looks empty.
- **Known limit:** something in a row, without a name of its own, can go by its help text or placeholder if its app couldn't
  tell which text is its label. Outside rows it has no name then.

## Whose a frame is that its page hides

A page can say that its frame is nothing (`<iframe role=none>`, `role=presentation`). Both browsers then give what is in it as a group
without a name instead of as a page, so it looked like the page's own: a website with a Never was read and clicked in such a frame. Before
the mend that was so in both browsers on macOS 15 and 26, and with it in none of about 70 ways to hide a frame (run 52543850011,
`crates/mac/tests/mac/cases.rs`).

- **Chrome says whose it is.** The group has the address of the frame's page (`AXURL`). A picture with links in it is a group with an
  address too, one that the page chose. What tells them apart is that everything inside a page lists `AXFocusableAncestor` among its
  attributes, and the page itself doesn't. That is from Chromium's source, and held on both systems. A Chrome that lists it no more would
  make each of those pictures a website of its own, which the row `no-frames` shows. All with an address is asked, whatever it is called,
  but for links and pictures.
- **Safari doesn't say.** Each part of a page tells where its page's text begins (`AXStartTextMarker`). If that is another place than the
  page itself tells, or none, the part is another page's, and its website can't be told, also if it is the same as the page's around it. A
  page can change between the two answers, so both are asked anew, three times at most.
- **A PDF inside a page can't be told in Safari**, also if it is the page's own (run 52561581917). Neither its text nor anything else in it tells a place where it begins, and nothing in it has an address. In an ordinary frame the page around the PDF does have the address of the PDF, but thirdhand doesn't go by that yet. All of it is one page that can't be told, however many parts Safari gives it: with a page for each part, the engine took the outer ones for empty and left the PDF out for everybody, at Full too (run 52578100395). By itself in a tab, a PDF's text is outside of any page. It was there after 10.6 to 11.5 seconds on macOS 15 (same run). On macOS 26 it was there after 10.8 seconds, and the second one at the first read (same run), and after 0.5 seconds in run 52588107808, where the rows before had opened other PDFs in the same Safari. Perhaps only the first one is slow; that isn't measured. The engine takes a browser's window without a page for a website that can't be told, so the rules for websites hold there. Before the mend a PDF was told as the page's own, whoever's it was, unless it stood in such a frame. Chrome shows a PDF in a page of its own that can't be told either. It still said that it was loading after about 12 seconds, though the PDF's words were there by then, and it did so before the mend too.
- **Safari can leave a PDF in a page out altogether.** With PDFs opened one after the other in the same Safari, 89 of 100 were missing with
  the mend and 90 of 100 without it (macOS 15 and 26, 50 each, five ways to put one into a page, run 52609331804). Most that were told were among
  the first five. A read with macOS's own calls didn't find them either, nor did a look 15 seconds later: Safari lists something in the PDF's place,
  and macOS says of it that it is gone (`kAXErrorInvalidUIElement`). The agent hears the rest of the page and not that something is missing.
  With a Never for another website, space and x were refused in all 179. Why Safari does it isn't known, and whether loading the page
  again helps isn't measured, nor what a key does if the person put the cursor into such a PDF.
  Whether thirdhand's own reading sets it off isn't measured either: that half of the trial could never read the page. The rows call one that Safari tells and
  the hands don't a fault, and else say that it isn't shown.
- **Keys go by what the browser names.** While the cursor was in a frame of a website with a Never, both browsers always named the
  button or field in the frame itself (`AXFocusedUIElement`), however the frame was hidden, so each key was refused: 192 of 192 on
  macOS 15 and on 26 (run 52610571303, `crates/mac/tests/mac/keyed.rs`). A browser that named the page around the frame, the frame's box or
  nothing would have its keys judged by the page around it alone. None did; the row is red if one does.
- **A page that moves the cursor just as a key comes** (macOS 15 and 26, runs 52788969211, 52793994660, 52812630353 and 52850974921,
  `crates/mac/tests/mac/moved.rs`). The page is busy for 40 to 150 ms and then has the cursor in another field, with Chrome in front and behind. A letter went
  into the password field 437 times, and the agent heard of it 436 times. Once it didn't, on macOS 15 with Chrome in front, and the row is red for it (run
  52850974921): the page moved the cursor 1 ms before the key came, and the agent heard only that the key was sent and isn't confirmed. The only sign there is
  that Chrome names the new field, and it can name it late. That is read in the code; the cause of this one isn't measured. A Return went into another form 480
  times, and each time the agent heard of it. Of 414 letters in an ordinary field 20 weren't told: the letter was read there, and the cursor still where it had
  been. Why isn't known. One more look at once didn't help (13 of 163 with it), so it isn't done and isn't in these numbers. With the moves spread over 1.2 s, 15
  of 300 keys went into the password field. In Safari none of 604 keys arrived (run 52793994660): for a letter it can't be told what has the cursor, and Return
  was given up as "It keeps changing", also on a page that was still. 0.3.2 does the same (0 of 14, run 52813183632). In the last two runs Safari's rows show
  nothing, as other windows covered its window.
- **What it costs** can't be seen among the rest: half of the reads of the rows took up to 17 ms with it, and up to 19 ms without.
- **Not noticed:** Chrome answers for a whole window at once, and what it couldn't tell there is left out without a word. A frame whose
  address was left out like that would be the page's own. By Chromium's source that answer is only ever left out where there is no address,
  so this hasn't been seen.
- **A row or cell without a name goes by the words in it**, but not by those of a frame: they are another website's.

## An error means that nothing was done

Once something was asked of the app, only its answer that it has no such action or value is an error. Everything else is
`Silent`: a button that closes its own window is gone when its app wants to say so. Whether a control takes a value is
asked before anything is done to it, so a field that takes no text doesn't get the cursor either. An app that doesn't come
forward in time is `Hung`, though it may still come: the engine gives the front back in that case too.

## An app's own list is opened for a moment, from behind

A list in AppKit or SwiftUI that was never open lists no items. So `Unfold` opens it once, reads its options and shuts it
again at once, while the app stays behind. From then on an item is pressed while the list is shut, with its name read again
just before. Nothing else here opens a menu: no context menu, no menu button on a page, not the menu bar.

- **The front never changes, but two things can be noticed.** The app's window comes over the person's with the list and is put
  back after it, and the list takes the keys that are pressed while it stands. With a key of the person's every 10 ms (run
  52212610875, 256 of 256 opened, read and shut) the window lay over theirs, by the kind of list, for 47 to 60 ms in the median on
  macOS 15 and 101 at most, and for 52 to 111 on macOS 26 and 198 at most. With nobody typing it was 32 to 41 ms on macOS 26, and 58
  at most (120 openings, run 52217048063).
- **So it needs a pause of the person's:** 1.0 s without a key, a click or a movement, looked at once more right before the press.
  Anything they do after that breaks it off.
- **A key of theirs can still fall into it, and then it can do something in the app.** Return, Space, and Down with Return chose an
  option in the open list; a letter that came just after it went into the form's field; Return pressed Save and Escape pressed
  Cancel. So it is told that a key went there, never which, and nothing counts as unchanged after it. The same for
  every other way in which an app has their keyboard by our doing: the front lent, or an app that came forward by a step. Whether the list shows
  another option than before is read each time.
- **The focus on the list first doesn't keep the keys out.** It kept every letter from the field (0 of 128 openings, 54 of 128
  without), but on macOS 26 Return and Escape reached the form's default buttons without any focus: Save once and Cancel once in 20
  presses each. It would
  also move the app's own focus. So it isn't done.
- **Why it isn't done with the front lent any more.** Coming forward, being read and showing the list had to fit into 170 ms.
  SwiftUI's lists on macOS 15 were there only after 180 to 697 (run 52206955920), and an app that was merely busy was said not
  to answer (run 52210174424). And while it was lent, all of the person's keys went to the app. From behind, 152 of 152 opened (macOS 15
  and 26, run 52206955920). A list may come as late as the call allows now, about 1.3 s; what is kept short is how long it stands.
- **Catalyst's lists are refused.** They open from behind, but their options aren't inside the pop-up, so they aren't read.
- `AXValue` set on a pop-up answers "success" and does nothing. The answer is no proof that something was chosen, so
  the value is read afterwards and a wrong one is said.
- **Shut again, AppKit's list says of nothing inside it any more**, from the first moment on (macOS 15, 6 of 6, run
  52121756823). But the options read while it was open go on saying their names, and pressing one of them 2.8 s later chose
  it, and the app was told (6 of 6). So the hands keep them until one is chosen. Not measured: SwiftUI's lists.
- If thirdhand ends while a list is open, a second process shuts it, also one that comes up to 1 s later [guess].
- **On another desktop it opens too, and takes their keys unseen.** With their app or the form in full screen, or the form minimised
  or hidden, the desktop and the front never changed, their app got none of the keys pressed while the list was open, and Down with
  Return chose an option (macOS 15 and 26, runs 52220455748 and 52221833586). Such a list is never among the windows on the screen, so one is known by a menu window of
  the app's, on any desktop, that wasn't there before the press; macOS 26 keeps an old one that nobody can see.
- **It is told to shut as soon as its options are read,** also if its window wasn't seen yet. That shut it 400 of 400 times, 7 to
  57 ms later, none came back, and with none open it did nothing (the same runs).
- **That the app has answered the press says nothing of the list.** The answer came about 0.5 ms after the press,
  and the list up to 46 ms after it on macOS 15 (83 openings) and up to 117 ms on macOS 26 (71, run 52164472338). Taken for shut
  too soon, one stood there for 0.3 s after the front had gone back. So a list counts as shut only once its window or its options were there and its window is gone. If
  that isn't so 200 ms after it was read, the agent hears that it may still open, no other list is opened, and the hands look out for it for 10 s [guess] and
  shut it as soon as it comes up, also if the person has clicked elsewhere meanwhile. Once they click in that app while the list is there, it is
  theirs and is left alone.
- **One that doesn't shut counts as open for as long as it is seen,** however long that is: a key of theirs is told, no other list is opened, and the
  answer says that it may have their keyboard. That the window server says nothing is neither open nor shut.
- **An app can keep the window of a list that is shut,** and only take it off the screen. Such a panel left the list of what is on the screen after
  32 to 99 ms, and never the window server's whole list until its app ended (5 of 5 on macOS 15 and on 26); one that was closed or let go had
  left both after 8 to 80 ms (run 52296247105). The whole list is needed, since a list on another desktop than the person's is only there. So one that was on the
  screen counts as shut once it isn't, while the window of its button still is or is closed. If that is only out of sight, they went to another desktop or hid the
  app, and the list goes on counting as open.
- **Known limits:** a kept window that never was on the person's screen counts as open until the app lets it go. And the next time its app opens it
  on another desktop, it isn't new, so its window isn't seen there: such a list is known only by its options, and told to shut by its menu.
  Once a panel that was only taken off the screen seemed to be there for 1.2 s (macOS 26, run 52290215131); the numbers above don't say why so long.
- **Escape goes only to a list that is seen open and has had its time to shut, and once.** One with a menu inside its button has to name its options
  still, 0.4 s after it was told to shut; if that menu is gone, the list is shut and gets no key, though its window can still be seen. One that never
  had such a menu, as in a browser, gets it 0.4 s after it was first seen. After a click of theirs in that app none is sent.
- **Known limit:** Escape goes to whatever has the app's cursor. If the list shuts between our last look and the key, it can press the form's Cancel.
- **Known limit:** a click that an open list swallows isn't told.
- **A list has their keys before it can be seen,** on another desktop some 60 ms (macOS 26, run 52279385504). So keys count from 100 ms [guess]
  before the last look that didn't find it, and never from before it was asked for. If it was gone again before it was ever seen, another
  option shown than before says that a key may have gone there: asked right after, and once more when the 10 s are over. **Known
  limits:** a key that shut such a list and chose nothing, as Escape does, leaves no sign and isn't told; nor is one if the app
  doesn't say what its list shows.
- A browser's own list on a page (`<select>`) is never opened. Typing the option's name into the closed list is the way that
  was decided on; it isn't built yet, and the hands say that they can't.
- **Which list is the browser's own:** Chrome has the chosen option inside it, or all of them if the page calls it a link.
  Safari tells nothing inside, so each was taken for a page's button and pressed: it stood open over the person's work, 4 s after
  the click and longer (macOS 15 and 26, run 52603834763). But `AXExpanded` can be set on each of Safari's own pop-up lists, also on
  an empty one and one that the page calls a button or a link, and on none of the page's own buttons there. Those all say
  `AXHasPopup`. A pop-up with the first sign or without the second counts as the browser's own.
  A combobox that a page makes says `AXHasPopup` too, and in Safari its `AXExpanded` can be set as well (macOS 15 and 26, run
  52618655545). It has another role, `AXComboBox`, so it isn't judged by these signs and is still used.
- **Keys open it too,** from behind and in front (macOS 15 and 26, run 52607122966): with the cursor on it, space, up and down do in Chrome and
  Safari, whatever else is held, and f4 in Chrome. They are refused there. Return, left, right, home, end and page down don't open it. A letter
  chooses at once and the list stays shut. Behind another app Safari doesn't say where the cursor is, so no key goes there at all.

## Some controls on a page take only a real click

Chrome answers "success" to a press of a control that has a role on an element of the page's own in a shadow root, if the
listener for the click is outside that root, and does nothing. Chrome's own settings are built that way. It doesn't name
`AXPress` for such a control, and whatever names it takes it (Chrome 159, macOS 15 and 26, runs 52188236780 and
52189515783; more in `FINDINGS.md`). So the names are asked before a press on a page, which takes 0.05 ms, and:

| It names no press and is a | What is done |
|---|---|
| button, checkbox, switch, link, radio button, tab | Clicked, **with the front**. Never pressed before, or it could be done twice |
| anything else | Pressed, as ever |

- **Why nothing is pressed first:** some tabs take a press all the same, and until run 52227919888 (macOS 15) one was tried first.
  There the page was late, didn't show it within 100 ms, was clicked as well, and did it twice. Nothing tells a page that is late from
  one that takes no press. A radio button or a tab is looked at right before the click, and left as it is if it is on.
- **Why the front:** posted to Chrome's process, a click reached the page 0 of 5 times in each of seven ways, and those made
  by AppKit put Chrome's window over the person's. As from the hardware, with Chrome in front, 118 of 120 did, and later 540 of
  540 (run 52191578498). The two that missed, both on macOS 26, aren't explained.
- **When:** as for all that needs the front. The person's rule for it counts, their hands have to be still, and it is looked
  at once more just before. If they have begun again there is no click.
- **Where:** it is brought into view, and Chrome has to say that this control, or something in it, lies at that point. It says what
  it last found there and looks again only then: just after a page was scrolled it still named what had been there before. So two
  answers in a row, 20 ms apart, have to say it. The top window there has to be Chrome's. If not there is no click, and the agent hears that
  something lies over it. If there was no time left for the second answer, there is no click either, and it is tried again.
- **It needs waits that end in time.** What launchd starts as `Interactive`, as it does the app (`agent.plist`), has them end up to 15 ms
  late; as `Standard`, or from a hosted runner, up to 85, whatever class the thread has (macOS 15 and 26, run
  52197548466). There, 5 of 15 clicks with the front ran out of time (run 52195187839). So the hosted tests are started by launchd too.
- **macOS counts our click as the person's**, whatever it is made with (270 of 270 on each system, the same run). Taken for theirs, it
  would say that they had gone on in Chrome, and Chrome would keep the front. So the hands go by when they posted it, and by
  how many clicks macOS counted meanwhile: if there was more than ours, it is the person's. Another copy of thirdhand can't
  know, and takes it for theirs.
- **Afterwards** the pointer is put back, unless the person has moved it. 15 ms after each part of the click it stayed there 360 of 360
  times; put back at once, 81 of 180. A click is never made a second time. One with a tick is judged by that, so one that missed
  is said not to have changed. Without a state to show, the agent hears that it was sent and not confirmed.
- Not tried: a second display, Firefox, and Electron's apps.

## What a menu says is up to a second old

Measured on macOS 15 and 26 with an app that enables Save only in front (runs 52084056373 and 52084822378).

- The first question about a menu, even for a title only, makes macOS keep the app's answers for 1.0 s. Asked from
  behind and then brought forward, Save still says disabled for the rest of that second. Asked 1.0 s or more before,
  or not at all, it says enabled within 10 ms of the front.
- **A press works only if a question just before was answered with "enabled".** Without one it answers "success" and does
  nothing: 23 of 23, also 1.2 s after the app came forward.
- Gone back behind, an item says enabled, and can be pressed, until that second is over.

So the hands ask from behind, wait the second out there, and then say that they need the front. Until it comes, the same
menus are answered from memory, because asking would start the second anew.

## Rows are used again for other rows

AppKit takes the views of a row that is scrolled away for another row (`prepareForReuse`), so the button told in Anna's row can
be Bob's by the time it is pressed. Whether it stays the same thing to Accessibility is measured by the contract test "a control
used again for another row isn't pressed".

- A control's number holds for one row, and for as long as that row says the same: its texts, names, links, fields, and what its
  buttons are called. Whether something is ticked or chosen isn't part of that.
- Only what we wrote is excused, once and for 2 s: in the field we wrote into, the very words we wrote. The next step takes that
  back. A button that is called something else once it was pressed, and a field after a key, cost a new look: the same place may
  show the next file by then.
- A row that says nothing but what its buttons and fields are called also goes by its place in the table: "Delete" may be in
  every row. So such a number is of no use once the table is sorted or a row above it is gone.
- Right before a control in a row is used, its row is read afresh. Another row, other words, or words that can't be read, and
  it is `Changed`: nothing is done, and the old number is gone for everybody.
  A row that says which file it stands for is known by that file where a part of it says nothing, as the pictures in a window
  for files do in list view (run 52324366217). Not on a page.
- **What that costs:** in a row whose words change all the time, such as a download's progress, a number from an earlier look
  is of no use. The agent has to name it, or look again.
- Outside tables nothing tells one row from another. A page that uses the parts of a list again without calling it a table
  isn't noticed [guess: Chrome gives such parts the same number].
- Only `AXTable` and `AXOutline` count as tables. AppKit's collection views use their items again too, and aren't noticed either;
  none was measured yet.
- Two rows that say exactly the same, with something to read in each, can't be told apart.

## A browser can leave a read unanswered

One read of so many had no answer in 1.5 s, on Safari's page just after it was up (macOS 26, run 52160882220); the cause is unknown. The
hands say so, and the test of the memory lets three of them pass, each printed, if the next read succeeds.

## A button in a closed window

An app can close a window and keep it, and may keep the button in there too, which could then still be pressed [guess: not tried on a Mac
yet; the shared contract test with the button "Shut" does]. So just before a control is used, the app is asked for its windows, in one
question. If the outermost thing the control is in isn't one of them, it is gone, whatever it says of itself. The same goes for a control
that can't say what it is in.

## Browsers build their pages for accessibility only when asked

Chrome shows no page at all until something asks for it (`AXEnhancedUserInterface`; Electron apps have
`AXManualAccessibility`). Asked once while Chrome was still starting, it forgot. So the hands ask again every 4 s for up
to 10 s, answer reads with "not ready" until there is a page, and take it back when they end.

## The person's windows after the front was lent

Coming forward, or opening a list from behind, raises the app's windows over others. The order the person had is remembered before and put back after,
and that stops as soon as they click or the front is lent again.

- **Coming forward without the windows is no way out.** SkyLight's call with "no windows" put the app's window on top
  at once, just as `activate` did, 6 of 6 each, and afterwards it was still over other apps' windows (run 52101824251,
  macOS 26, a test app).
- **A raise answers "success" even when the window stays under.** So only the window server's list counts, read after
  each raise. If the order isn't right after one round, there is a second.
- **A window of an app that isn't in front goes just under the top window of the app that is**, over that app's others
  (proof lane, runs 52101372255 and 52102307195). So the top one is raised first, then the others under it, from the
  lowest up.
- **The other windows of the app in front are never raised one by one.** Each would have the keys until the top one is
  raised again, so what the person types would go there: every time, on macOS 15 and 26 (run 52104174552). `activate`
  with all windows puts them on top in the order they have, and the keys stay where they are, 8 of 8 (run
  52106663818). What lay under all of them is raised before that, and what lay between the top one and the next
  after it.
- **The order counts once it has held for 100 ms.** An app may get to a raise late.
- The order is let go of if the front wasn't lent after all, if the app didn't come in time, once the person chooses an app, and at
  the next lending if they have clicked since. So an app that comes too late leaves its windows over those of other apps, and
  after a change of Space they may stay as the lending left them.
- **Not solved:** a window between two lower ones of the app in front ends up over both. One of its windows that lay
  under the borrowed app comes up with the others. If the app in front has no window, such as Finder on a bare
  desktop, the windows of other apps stay under the borrowed app's. None of this is in the receipt yet.

Once in 50 lendings in that run the borrowed app didn't come forward within 1.5 s (macOS 26). It is said when that
happens; why it did isn't known.

## Keys that a window for files would take

While a window for files, a sheet or a modal dialog is open, command keys are refused, except select all, copy, cut,
paste and undo. Command-Shift-G in such a window opens a field that takes any path, past the rules about files.

A file's name in such a window takes text, and that renames the file. So do "Rename", "Duplicate" and "Move to Trash" in its menu what they say. A
text that is set in the name while it is being written, as an agent's step sets one, renames the file as soon as the person presses Return: seen in
Safari's and Chrome's windows for opening on macOS 15 and 26 (run 52485152516). Keys sent to the app as ours are renamed nothing there. An agent that
does all of it by itself wasn't tried. So only what is known is used in the system's windows for opening and saving
(`crates/mac/src/panels.rs`), by the names that macOS gives its parts:

- its rows, its search field, the buttons that open, save and cancel, and Escape. Where a file is saved also the field for the new
  file's name, which is asked about like any other text, the pop-ups and tick boxes, and the buttons of a dialog over it;
- in its list and its search field keys that only move, letters and Space. Return is refused in both: it can open or rename a file.

Before a field there takes a text or the cursor, and before a click or the like outside a page, it is looked at what has the cursor: if that is a
file's name, nothing is done, as the name could be taken half written: a person's click on another file takes it so (run 52584617311). When another
app comes in front, macOS ends the writing by itself, and the file has the half name before anything is clicked (Safari and Chrome on 15 and 26, the
same run). So a click from behind couldn't be tried, and that "Cancel" took a name from behind in run 52535580441 may have been this. A click still
goes where nothing is known to have the cursor: otherwise an agent couldn't close such a window.

A part of such a window that doesn't say what it is isn't used, and costs nobody the rest. One of the windows themselves that can't say is waited
for. So is anything right on a window that says nothing at all, not even its role, as it could be a window too: nothing is written or clicked in that
app until it answers. Not seen so far.

Right before each key and each item of the menu bar it is looked at once more what has the cursor. If that can't be told, or if it is in a window that
isn't an app's ordinary one, nothing is sent while such a window is open: "Rename" brings up a field in a small window of its own, which says nothing
of a file. A key goes to a page or a field beside it only if no such window hangs on that one's window. Such a window is looked for on sheets over
sheets too (a browser saves a page as a PDF from over the one that prints), and around the cursor even if the app tells of none. It counts as one on
every window that it hangs on, so also on the one below the sheet that it is over. On macOS 15 a program of the
system's answers for a part of these windows too, and on 26 the browser alone. thirdhand doesn't find that program, by which an agent would have to
name it. It is on the list of what is off limits all the same, and no run has shown that line doing anything (52485152516).

While a window for files is open in one window, a page in another takes keys as before. A double click on a file is refused: it would open it,
and the question could not say which file it is.

## Which files a window for files would open

`files.rs`. The window is known by the names macOS gives its parts, `open-panel` and `OKButton`. An entry in it says which
file it is by its number on the disk, and the path comes from that, so a name on the screen counts for nothing. The files
are looked at again right before a press or a key. What is used in it and
where a key goes stands above.

In columns and pictures an entry has no row, only that name, so the name is told as one. A press on an entry selects it,
through its row or the list it is in, and in a list it unfolds a folder. Nothing is ever opened by it: where a page asks
for a whole folder, opening one from behind gives it to the page at once. Pictures don't show what is in a folder that is
selected. A package, a link to a folder and an alias are neither files nor folders here, so a press on one is asked about.

Which browser window it hangs on is asked in two ways, `AXParent` and `AXWindow` of the sheet. Both named the window with the page
that was pressed, in Safari and Chrome on 15 and 26, also with the person in another window (run 52403349427). Its own button names
no window. What the person did in that one in the last 20 s, by `theirs.rs`, makes the page unknown (`files/whose.rs`):

- A click or a key counts for the window that had the keyboard then, and for each that got it later until the one for files was seen.
- If both don't name the same window, or it isn't the pressed page's, the page isn't known.
- If one of them can't say, or the app was listened to for less than 20 s, the whole browser counts.
- A window for files gets the keyboard also when we bring it behind another app (run 52424634220). Only if its app was in front then, it can
  be what the person did, whichever window they clicked in by what the app said so far.
- Not noticed: they click in the window with the page, the app is late to say so, and they are in another app before the window for
  files comes. The other way round, one of ours counts as theirs while they type in another window of the browser with it in
  front: then nobody knows which page it is for, and the upload is refused.

## What is on the clipboard

Only the names of its kinds are asked for, of all that is there and not only of the first thing, and how often it changed:
`NSPasteboard.types` and `changeCount`.

- **A file** is one of these, by a part of the name: `file-url`, `promise`, `filenames`, and Carbon's `furl` and `hfs `.
- **Not known** is text with files in it (`flat-rtfd`), since only reading it tells whether they are more than pictures; a clipboard of
  which macOS names no kind; and one that changed while it was looked at. The person is asked about them as about a file.
- **Any other kind holds no file for a page**, also one we don't know. A browser takes a file only from kinds it has by name:
  [Chromium](https://github.com/chromium/chromium/blob/main/ui/base/clipboard/clipboard_util_mac.mm) from `NSPasteboardTypeFileURL`
  of each item, [WebKit](https://github.com/WebKit/WebKit/blob/main/Source/WebCore/platform/mac/PasteboardMac.mm) from the old lists of
  names and of promises. A picture that was copied as one goes in as before, though a page is given it as a file too: it is what was
  copied and shown, and says no name.

## Options in a page's own list

Some pages build a list from plain text, with nothing to press. Such a text counts as an option, and can be clicked,
only if it lies in what the page itself calls a list, directly or in a group. Other plain text can't be clicked.

## The window that asks the person

`mac_hands::question::confirm`. From left to right: “Don’t allow”, “Allow once”, and “Allow until it closes” if that is
offered. Its name and what it means come from the server (`server::longer`): in a job it is “Allow for this job”. The
window decides nothing.

- Return and Escape are a no whatever is chosen. So is a window that something closed. Tab chooses, Space presses.
- It comes up without the focus, so nothing that someone is typing ends up in it, and macOS can't give it that by
  itself: until it is clicked or called it says that it takes none. A click into it gives it that, or
  Control-Shift-Command-Space from anywhere. Neither is an answer, and the app in front stays in front.
- It takes no answer until it has had the focus for 0.7 s, where it was put, with no other window over it and nobody
  typing. So with a mouse it takes two clicks: one into the window, one on the answer. A Tab before that chooses nothing.
- It comes up beside the pointer, not under it. A button that the pointer lies on as the answers begin to count takes no
  click until the pointer has left it once.
- Any window over it counts, of whatever program, at whatever level, and also one that clicks go through. Only the pointer
  is let through, which is a window of the window server's, known by the program that process runs and not by the level.
  A window that says it can't be seen (`alpha` 0) isn't counted: many tools keep one over the whole screen.
- It counts no time itself. The server does, and hears whether the focus is in it: as long as it is, the minute doesn't
  run out, five minutes at most in all. One that waits for its turn doesn't count the focus of the one that is up.

`question::tell` is the same window for something the person should know, with the same rules. Its last button closes it, and Return and
Escape press that one. The one before it does something, such as opening System Settings, and leaves the window open.
`question::forward` puts whichever of the two is up over everything again, on the screen where they are. That gives no focus and
no answer, and the 0.7 s begin again.

**The combination** writes no letter on any layout, as it has no Option in it. VoiceOver's all have Control and Option
together. Space is in the same place under the same name everywhere. macOS lists its own combinations
(`CopySymbolicHotKeys`), and the test on hosted Macs sees that this isn't one of them. Another app may have it for
itself; then a click still gives the focus. It is taken only while a question is open.

**Who made a click or a key.** macOS notes the process that made an event in `kCGEventSourceUnixProcessID`. Measured on
15.8.3 and 26.7.3 (run 52070455613), with events that a program put in at the hardware, the session or straight at our
process, by the older calls, by `IOHIDPostEvent` and by System Events: all that arrived had the program's number, also
when the program had written 0 there first. Accessibility's press comes with no event at all, and there is nothing
here that takes one. An own mouse or keyboard made in software was refused, to root as well.

**That a real device gives 0 is not measured.** Hosted machines have none. A real press of each button is on the
list of checks by hand.

What it can't keep out:

- A program with the Accessibility permission may change the person's own click on its way, or move the pointer under
  their finger. It could as well work the other app itself.
- A program may show a window that looks like this one, or write into thirdhand's memory if it can.
- Clicks through screen sharing, and those that a mouse tool or an aid makes for the person, come from a program. They
  shouldn't count [not tested]: such a person can't say yes here yet.
- A see-through window of another tool over the whole screen, at a higher level, keeps every answer away. The question
  then ends as a no.

**With a screen reader.** VoiceOver's own press comes from Accessibility, like an agent's, so it doesn't count. The keys do:
the question is read out as it comes up, with the combination. Once the focus is in it, Tab says the answer it goes
to, and Space gives it [not tested with VoiceOver on: that needs a real keyboard].

## Single apps only, from macOS 27.3

From 27.3 (14 December 2026) a person can allow thirdhand for chosen apps instead of all of them. None of this is measured
by us: hosted machines have 15 and 26. Where it comes from is on HAND-7.1's page, part 4 and 5.

- `AXIsProcessTrusted` says yes as soon as one app is allowed. So each app is asked about by its bundle identifier, before it
  is read, used or listened to, and before it is started. The key for that is looked up while running, since older systems
  don't have it. There the old question stays.
- If the answer is no, nothing is done. The app asks the person for it first ([mac-app.md](mac-app.md)). If it is taken away in the
  middle of a call, the agent is told "macOS doesn't allow this app". No call goes to the app: at
  "Ask First" one would bring up a question of macOS's, and keys sent to it are dropped without an error.
- `knock` is the one exception: one harmless call, so that macOS asks the person at "Ask First". Only thirdhand's own window
  makes it, once as it opens.
- macOS can say yes and still refuse with -25211. That is told in the same words, wherever in a read or an action it comes,
  and never as an empty window.
- **After the front was borrowed**, the windows that lay over the app's are put back by asking their own apps. Those that
  aren't allowed are left out, so their order can be another one then.
- **The person's own side asks no app**: when they last touched something comes from macOS's counts, who is in front from
  AppKit's reports, and the stop key is a hot key. Only which app has the keyboard is asked of Accessibility, for the whole
  system. Not known: whether that is answered with chosen apps only. If it isn't, keys that need the front aren't sent, and
  a question of macOS's that says nothing of itself to AppKit isn't noticed before the front is asked for.

## The stop key

`person::stop_key` hears of Control-Option-Escape whatever app is in front, through the same handler as the question's
combination, which tells them apart by number. By Apple's header (`CarbonEvents.h`), every program that asked for a
combination hears of it, unless one asked to have it alone: then only that one does, and the others aren't told. Two copies of
thirdhand both hear it once.

So another program can take the key at any time, and `person::stop_key_now` looks whether one has. It asks macOS to have the key
alone and gives it back. Measured on macOS 26 with a second program (run 52201898043):

- While we have the key ourselves, that is refused each time, whoever else has it. It says nothing.
- After letting go of ours, it is refused if another has the key alone, 200 times of 200, whether that one came before us or
  after. If nobody has it, or a second one only shares it, it never was.
- Ours is gone for 0.08 to 0.16 ms on average, and for 3.3 ms at most in 1,200. It came back each time. With one look every 5 ms, 1
  press of 30 was lost, and without any 0 of 30.
- Once the other program has ended, ours is heard again.

A press can be lost, so the app never looks while a call runs in the same copy: only as a call begins while no other runs, for
`status`, and when Third Hand is opened, at most every 10 s. A second copy, such as the test version beside the stable one, doesn't
know of the first one's calls, and its look can lose a press for both. Nobody is told of a lost press, since nobody hears of it: whoever
sees an agent go on presses again. **The limit:** a key that is lost in the middle of a long call shows only at the next one. If macOS ever doesn't give
ours back, that counts as lost at once, and it is tried again at every look, without the 10 s. If the
main thread doesn't get to the look within 250 ms, the look isn't done at all: an agent could be at work by then. Two copies of
thirdhand that look in the same moment can each take the other for another app. That is rare, and right again at the next look.

Not measured: the key while VoiceOver is on, whose own keys are Control and Option.

Not measured either: a program with the Accessibility permission can switch off macOS's own combinations while it is in front
(`PushSymbolicHotKeyMode`), as remote desktops may. If that holds for ours too, the stop key does nothing there, though it
was said to work.

## Started by launchd

Measured by the lane that builds the app, on macOS 26 with a program that launchd started through `SMAppService` (run
52120092898): the front was borrowed and given back five times, 3 to 38 ms each way by macOS's reports. The second process
that shuts an open list counts as thirdhand for macOS and has its permission.

## Which window of an app the person used last

Before something is put into a window, it has to be known whether the person is in it. For each app that is worked in, `theirs.rs` keeps in
which windows they last pressed a key or a button, and when. It never has which key or where: macOS says when the last one was, and
the app says when another of its windows gets the keyboard (`AXFocusedWindowChanged`). A key or a click counts for the window that had the
keyboard then, with its app in front.

- A click less than 300 ms before another window gets the keyboard was meant for that one [guess].
- If the app hasn't said which window has it, what they did is kept with no window, and whoever asks has to count it for every one.
- An app can tell late. So what they did since its last word counts for the window before and for the one now.
- 32 windows are kept for each app, and an older one is then counted as not known. All of it is in memory only, and gone with the app.

## When the app in front ends

Measured by quitting, forcing and killing the app in front, 5 times each on both systems (run 52121756823). They differ:

- **macOS 15:** 15 of 15 times the login window was reported in front first, and 0.2 to 2 ms later that the app had ended.
  No other app was put in front for 0.9 s, when the trial brought one itself. A locked screen begins with the same report.
  So the record is told that the system has the front, then that the app has ended, and if the front was only lent to that
  app, the person's is asked for at once.
  Once macOS passed that request over, and no app was in front for 10 s (run 52198521034). So it is asked for again
  until it is there, as when an app came forward by itself.
  Twice in one run macOS 15 did put Finder there, 8 to 11 ms after the process had ended and 14 to 27 ms before AppKit had lost the app
  (run 52220211873). So the next point holds for both systems.
  If the person's own app ends and they click nothing, nobody has the front, and there is nobody to give it back to: an agent's `front` was
  refused for that after 10 s, some 14 s after the end (run 52488502846). It would have stayed so until an app came. So once the
  engine wants to know whose the front is, and nobody has had it and their hands were still for 1.5 s, Finder is asked for.
  Not sooner: Spotlight can have their keys then, and it isn't told as the app in front.
- **macOS 26:** 15 of 15 times the app that had been in front before was reported in front, and 0.3 to 5 ms later that the
  other had ended. Until then macOS often still says that it runs. A third app can come instead of the person's: twice in one run
  it was Finder (52215233225). AppKit still had the app that was killed, so Finder was taken for the person's choice, and stayed. Its
  process was gone by then, so now that counts too.
- **What the person clicks just then is their choice, and stays.** On both systems their click on Finder's window was lost: on macOS 15
  because their app was asked for at once, on macOS 26 because macOS itself put their app there up to 90 ms after the end, over a click
  made 40 ms after it (run 52218294024). So it is looked up what lay under the click, as the windows lay before it. On another app's
  window or on something in the Dock, nobody else is asked for; and if macOS then puts theirs there after all, the app whose window they
  clicked is asked for. If it can't be known, theirs is asked for only after 0.1 s without a change.
  Where they clicked is noted within some 5 ms while the front is lent, so a hand that goes on at once changes nothing. If what they clicked in the
  Dock is no running app, such as a folder, and nobody has come 1.5 s later [guess], theirs is asked for: else what they type goes nowhere.
- **A process that was killed is still there for up to 69 ms,** and says anything of its windows meanwhile. macOS marks it as ending, and that
  counts as ended, before any other reason.
  Only that, or that the kernel knows no such process. That it won't say is no end: it refuses the long answer about another user's process, such
  as an installer that runs as root, and gives the short one about everybody's (by Apple's source, `proc_info.c`).

## What shows that a person called an app

**thirdhand has no keyboard listener. It doesn't receive what a person types, and Accessibility stays the only permission.**
That is decided, so don't add one: no event tap, no global monitor for keys, not even one that throws away all but
Command-Tab.

A click shows in macOS's own counts. It counts as calling the app that comes only if it was in a window of that app, in the Dock or
in the menu bar; anywhere else the person went on with something of their own. For that the windows are noted before each step,
after the front went back, and as one opens, and the click is taken to have been where the pointer is when the app comes. What
that gets wrong, each time by taking the front back once: a click on the Dock and away from it at once, a Dock that hides,
and a link in their own window that opens the app. And the other way round: if they click in their own window and then move
the pointer onto one of the app that comes, or into the menu bar, the click counts, and that app keeps the front. The same if a window of theirs opens
over that app's after the last such note, and they click in it before the next one: the note says that the app's window lies there. If
the app comes by itself just then, it stays in front of what they clicked in, and they have to switch back. The counts also say when the last key was pressed, but not
which. While Spotlight is open, the keyboard is said to be Spotlight's, though the app in front stays the same, and its
keys count as any others (both systems, the same run).

What macOS tells anyone who asks, without any permission, on macOS 15 (runs 52126161534, 52132010935 and 52133581778). Real
switches were made with keys as from the hardware; in the 77 other tries an app was brought forward while somebody typed,
wrote capitals, saved, copied or was in a launcher.

| Sign as the app comes forward | Real switches | Our own doing |
|---|---|---|
| The Dock has a second window over the whole screen: the app switcher | 54 of 79 by Command-Tab, fewer of the quick ones | 0 of 77 |
| Command, Shift or the like changed within 100 ms, and none is held | 79 of 79 by Command-Tab | 4 of 15 while saving, 1 of 15 with capitals |
| Spotlight's window went within 300 ms | 12 of 13 by Spotlight | 7 of 8 while somebody was in Spotlight |

The first is good enough, and counts as calling an app, like a click. It is looked for only when an app comes within 10 s after
we did something, and compared with how many such windows the Dock had before that. On macOS 26 it is still to be measured.

A switch it misses, soon after we did something in that app, is taken back once. For the second try, a change of a modifier alone
is too weak: within 0.3 s before the app came there was one in 7 of 15 tries with capitals and in 12 of 15 while saving. And it
says nothing of Spotlight, where the last one is about 4 s old by then (13 of 13), or of another maker's launcher.
