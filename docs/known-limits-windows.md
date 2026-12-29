# Known limits of thirdhand on Windows

_A draft for the first Windows release. What isn't decided or measured yet stands at the end._

**What it refuses, and says why**

- **A row far down in a long list** of some newer Windows apps (those built with WinUI 3). When the list scrolls to the row, Windows shows the name of another row there for a moment. thirdhand then doesn't click, as it can't tell that it is the right one. No wrong row is pressed. It happens now and then, not every time. _Instead:_ have the agent look again and click the row once more. The list has moved there by then, so that should work, but we haven't measured it. A later version will wait until the row has its own name.
- **Keys in Chrome, Edge and apps built on them, while you are in another app.** They lose nearly every key that comes from behind, so thirdhand sends none. Clicking, writing in a field and choosing in a list work from behind. _Instead:_ have the agent use the page's own buttons, or leave the browser in front.
- **Pasting a file into a page** works only while that browser is the app you are in. _Instead:_ have the agent use the page's own button for choosing a file, or bring the browser forward yourself.
- **Parts of the windows for opening and saving a file:** the type of the file ("Save as type"), the bar with the folder's address, "New folder", and the field in a window that only chooses a folder. _Instead:_ have the agent write the file's whole path in "File name", or do that part yourself.
- **Digits typed into Calculator.** thirdhand can't tell there where a key would go. _Instead:_ the agent can click Calculator's buttons.
- **While the PC is locked** nothing is done. _Instead:_ leave it unlocked while agents work, if where it stands allows that.

**What thirdhand doesn't notice**

- **If you end thirdhand with the Task Manager**, a browser it was working in can go on drawing its pages though they are covered, which costs some power. If you quit thirdhand itself, that doesn't happen. _Instead:_ quit it with `thirdhand quit`.

**Before this can be published**

- The Task Manager entry: what ends that state. To be checked against run 52489293615. The part about quitting is true only once the "previews end" change is in.
- A page that the browser made ready before it was shown: the last trial decides whether thirdhand waits 3 seconds after a link (then that is a limit) or not. A tab that the browser had thrown away to save memory isn't measured.
- Keys and a cursor that moves (`pu/cursor-last`): whether a busy page needs an entry.
- Firefox: an entry if its change isn't in.
- What holds on both systems and stands in `known-limits.md` for the Mac: a click on a row, arrow keys in a list, browsers it doesn't know, a page that is busy.
