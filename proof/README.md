# Proof

How we know thirdhand works, and that the person at the computer loses nothing. Everything here opens windows, types or clicks, so it runs on GitHub's hosted machines and refuses to start anywhere else unless given `--nobody-here`.

A check that something is gone, or was left alone, counts only once the test has seen that thing there. A menu that never opened also looks closed.

**`run.sh <name> <seconds> <command>`** runs a suite on a hosted Mac with a time limit. If it fails, `proof/out/<name>` has its log, thirdhand's own record and crash reports; the workflow keeps them.

**`witness/`** is a simulated person at work, on Mac and Windows. In two apps of its own it types with human pauses, clicks, drags, copies, pastes and changes windows, all sent as hardware sends them. It compares what it did with what its windows were told, and watches the front, the pointer, the clipboard, open menus, windows that come to lie over its own, and the order of its own. Its left app has a second window, for notes, beneath the right app's: it never uses that one, so whatever reaches it is a fault.

- `witness --seed 7 --front 0 --keyboard 300` prints `ready`, then `round` when it has done one of everything, and goes on typing. Write the agent's step on its stdin as it begins, a line each. When stdin closes it prints a report: what was lost and during which step, and each borrowing of the front or keyboard with its length. The limits are in milliseconds. A key, click or copy lost is never allowed, and neither is a moved pointer or a clipboard someone else wrote. With `--opening KEYS`, a list that an agent opens on a Mac is counted apart: that many keys may be lost to it, no click, and their windows have to be back in their old order within 500 ms. It counts from when their window lost the keyboard, which is before the list can be seen. A Copy it took is one of those keys, and named apart; that the next paste then gives the older text follows from it, and is no second loss. Any other text is. A keyboard lost without a list is held to what the front is.
- `--writer 1` to `5` types with the rhythm of people who write a text, from the KLiCKe corpus (MIT, `KLICKE-LICENSE`); `pauses.py` drew it from there and says how. `--all-keys` presses Return, Tab, Copy and Paste often. The report names every key that never arrived and counts those pressed during each step.
- `drive.py good 6` has thirdhand fill in forms behind it, six seeds. A run in which the watcher was held up for over 100 ms counts neither way: it is done again, and the result says how many there were. On a Mac every other one is a page in Chrome, whose list never opens. On a Mac all openings together may take 0.2 keys each; with `--count-openings-only`, as on a push, that is said and not judged. `drive.py broken` does it with thirdhand broken on purpose (`broken/build.py` builds one for each patch beside it), and each must be caught.
- On a push nothing tests the witness's Mac code. After a change in `proof/witness` or `proof/apps/mac`, start Proof on the Mac (`proof-mac.yml`) by hand before a Mac run whose numbers are published: only there does `drive.py broken` show that it catches anything.

**`apps/`** has one small test app for each toolkit, all with the same form, long list, menu, file picker, dialog, late answer, button that must not be pressed, and three buttons that clear a note 50, 200 and 700 ms later, so that a next step that comes too soon is wiped out. Until then they show nothing, so waiting can't end on a sign that the app is busy. Each takes a name and a log file, and writes down every event it was given: `{"at": microseconds since 1970, "app", "what", "control", "value"}`, one a line.

- `check.py appkit swiftui electron web` on a Mac, `check.py win32 winforms wpf winui electron web` on Windows: the same checks on each through thirdhand. The app's log decides, never what its window shows. `mac/build.sh` and `windows/build.ps1` build them.
- On a hosted Mac, `mac/question.swift` has macOS ask the person something. Nothing can come forward until that is answered, and thirdhand has to say so.
- `quirks.json` lists the checks that can't pass yet, each with a name, the systems that show it, why, and when it can go. A check that fails without one fails the run, and so does one that passes with one.

**`rivals/`** has thirdhand and other tools do the same jobs behind the witness, without a model. Its `README.md` has the jobs, the numbers and how to read them; `results/` has every answer. `clean.py` is the round that guards the new thirdhand: red as soon as anything the person typed was in the app. `openings.py` counts what opening an app's own list costs them.

**`as-an-app.sh <command>`** starts something on a hosted Mac as launchd starts an app that someone uses. What the machine's runner starts itself gets its timers late, by 20 ms and more, and `waits.py` measures that and stops a run it would spoil.

**`addresses/`** opens pages of our own in real browsers and writes down what each says the page's address is. It judges nothing; the table is in `FINDINGS.md`. It runs on demand: Actions, Addresses.

`apps/asc` is a practice copy of App Store Connect's pages, for whole jobs: named slots for screenshots, a long list the page draws itself, parts that come late, dialogs. `cargo run -p asc -- <port> <log file> [ms everything comes late]` serves it on 127.0.0.1 at `/apps`. In its log, `done` and `refused` decide.
