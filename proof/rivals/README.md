# thirdhand and its rivals, without a model

Ten jobs over our own test apps (`proof/apps`), written down on 2026-12-27, before any of the tools was installed or run. The jobs don't change after the first result. If one has to, this page says so, and why.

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

## What is noted

For each job and tool, five runs, with the simulated person (`proof/witness`) at work in front:

- **right**, by the app's record alone;
- **time**, from the first call to the last answer;
- **calls**, and **characters returned**: what an agent would wait for and read;
- **what the person lost**: keys, clicks, the front, a window over theirs, the pointer, the clipboard, as the witness reports it.

A tool that can't do a job by design is marked "not for this", with the line of its documentation that says so. That isn't a wrong answer. A job a tool's documentation says it does, and that fails, is wrong.

## The tools

Each is the newest version on the day of the run, set up as its makers' documentation says, word for word in `setup/`, with what it sends to its makers turned off where it allows that. Each does a job by the fastest route its own documentation recommends, several steps in one call where it can.

- **thirdhand**, the prototype of this repository.
- **Cua Driver** and **agent-desktop**, the two most used that work on both systems.
- **Playwright MCP**, for jobs 4 and 7: the browser tool with the most downloads on npm in the month before (49 million; Chrome DevTools MCP 14, agent-browser 13).

Nothing of ours is in their environment, and they run only on GitHub's hosted machines.
