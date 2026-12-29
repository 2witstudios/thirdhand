# Known limits of thirdhand on Windows

_A draft for the first Windows release. What isn't decided or measured yet stands at the end._

**What it refuses, and says why**

- **A row far down in a long list** of some newer Windows apps (those built with WinUI 3). When the list scrolls to the row, Windows shows the name of another row there for a moment. thirdhand then doesn't click, as it can't tell that it is the right one. No wrong row is pressed. It happened in most runs of our test with such a row. _Instead:_ have the agent look again and click the row once more. The list has moved there by then, so that should work, but we haven't measured it. A later version will wait until the row has its own name.
- **Keys in Chrome, Edge and apps built on them, while you are in another app.** They lose nearly every key that comes from behind, so thirdhand sends none. Clicking, writing in a field and choosing in a list work from behind. _Instead:_ have the agent use the page's own buttons, or leave the browser in front.
- **Pasting a file into a page** works only while that browser is the app you are in. _Instead:_ have the agent use the page's own button for choosing a file, or bring the browser forward yourself.
- **Parts of the windows for opening and saving a file:** the type of the file ("Save as type"), the bar with the folder's address, "New folder", and the field in a window that only chooses a folder. _Instead:_ have the agent write the file's whole path in "File name", or do that part yourself.
- **Letters and digits typed where thirdhand can't tell what has the cursor**, as in Calculator, or in an app that draws everything itself. No such key is sent. _Instead:_ the agent can click the app's own buttons, in Calculator each digit.
- **Firefox, and browsers built on it:** pages can't be read or used. Firefox doesn't tell whether it is drawing a page, and one that lies behind other windows can be old. Its tabs can still be changed. _Instead:_ use Chrome or Edge.
- **While the PC is locked** agents only read, and of a web page not even that. Nothing is done, and nobody is asked. _Instead:_ leave it unlocked while agents work, if where it stands allows that.

**What thirdhand doesn't notice**

- **If you end thirdhand with the Task Manager**, it stops in the middle of what an agent is doing. An app that was in front for the agent can stay there, and what you type next goes into it. The agent may not hear whether its step was done. A browser it was working in can also go on drawing its pages, though they are covered, until thirdhand runs again, which should cost some power. _Instead:_ quit it with `thirdhand quit`.
- **A busy page** can be old for as long as it is busy, also when it is in sight. The agent can then press a button that has just become another one, and **you aren't asked about the one that is really pressed.** _Instead:_ wait until the page reacts again before an agent goes on. For something that matters, press it yourself.
- **A click on a row in a list, table or tree**, on a web page or in an app, is mostly taken for choosing that row and nothing more. If its name is longer than four words, you aren't asked, whatever it says, even "Delete". If the page or app does something at that click, it happens unasked. In a window for opening or saving a file you are asked about each such click. We know this from how thirdhand is built and haven't measured which pages do it. _Instead:_ for a website or an app where that matters, set a rule that says Never for all of it.
- **Arrow keys in a list, table or tree.** In many of them, moving to a row also chooses it. You aren't asked about an arrow key there, nor about Home, End, Page Up or Page Down. We know this too only from how thirdhand is built. _Instead:_ the same, a Never for all of that website or app.
- **Browsers it doesn't know.** It knows Chrome, Edge, Chromium, Brave, Arc, Opera, Vivaldi, Firefox, LibreWolf, Waterfox and Zen. It treats any other as an ordinary app. So you may not be asked before an agent goes to an address there or gives a website a file, and your rules for websites may not hold for either. _Instead:_ don't let agents use such a browser.

**Before this can be published**

- The Task Manager entry is measured (run 52489293615), but true only once the "previews end" change is in.
- A page that the browser made ready before it was shown: the last trial decides whether thirdhand waits 3 seconds after a link (then that is a limit) or not. A tab that the browser had thrown away to save memory isn't measured.
- Keys and a cursor that moves (`pu/cursor-last`): what is left on a busy page, with its number. If a key still lands in a password field, the lead first.
- The Firefox entry is true only once its refusal is in (`pu/firefox-refused`, trial running), together with the page mend.
- The four entries that hold on both systems (a busy page, rows, arrow keys, unknown browsers) are taken over from the Mac's page as far as it goes by the shared engine. The one on clicks in a window for files is 0.3.1's.
