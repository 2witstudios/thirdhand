# Known limits of thirdhand on Windows

_A draft for the first Windows release. What isn't decided or measured yet stands at the end._

**What it refuses, and says why**

- **A row far down in a long list** of some newer Windows apps (those built with WinUI 3). When the list scrolls to the row, Windows shows the name of another row there for a moment. thirdhand then doesn't click, as it can't tell that it is the right one. No wrong row is pressed. It happened in most runs of our test with such a row. _Instead:_ have the agent look again and click the row once more. The list has moved there by then, so that should work, but we haven't measured it. A later version will wait until the row has its own name.
- **Keys in Chrome, Edge and apps built on them, while you are in another app.** They lose nearly every key that comes from behind, so thirdhand sends none. Clicking, writing in a field and choosing in a list work from behind. _Instead:_ have the agent use the page's own buttons, or leave the browser in front.
- **Pasting a file into a page** works only while that browser is the app you are in. _Instead:_ have the agent use the page's own button for choosing a file, or bring the browser forward yourself.
- **Parts of the windows for opening and saving a file:** the type of the file ("Save as type"), the bar with the folder's address, "New folder", and the field in a window that only chooses a folder. _Instead:_ have the agent write the file's whole path in "File name", or do that part yourself.
- **Menus and most keys in the windows for opening and saving a file.** There, a key or a menu could rename a file or throw it away. No menu is used, and a key is sent only while the cursor is in the field for the file's name, in the search field or on a button, and there only some. Rows can be clicked, and so can the buttons that open, save and cancel. _Instead:_ have the agent click, or write the file's whole path in "File name".
- **The window that only chooses a folder, and the older windows that show files as the Explorer does,** aren't measured. An agent is kept from everything there that thirdhand doesn't know, so it may be refused more than it has to be. _Instead:_ do that part yourself.
- **Letters and digits typed where thirdhand can't tell what has the cursor**, as in Calculator, or in an app that draws everything itself. No such key is sent. _Instead:_ the agent can click the app's own buttons, in Calculator each digit.
- **Firefox, and browsers built on it:** pages can't be read or used. Firefox doesn't tell whether it is drawing a page, and one that lies behind other windows can be old. Its tabs can still be changed. _Instead:_ use Chrome or Edge.
- **While the PC is locked** agents only read, and of a web page not even that. Nothing is done, and nobody is asked. _Instead:_ leave it unlocked while agents work, if where it stands allows that.
- **While a screen saver runs that doesn't ask for the password**, clicking and writing from behind go on. A key isn't sent, and nothing is done that needs an app in front. Behind one that asks for the password it is as while the PC is locked. _Instead:_ turn the screen saver off while agents work.
- **While Windows shows a screen of its own**, such as an administrator's question or the one after Ctrl+Alt+Del, no step is done. _Instead:_ answer or close it yourself.

**When you are asked**

- **You need a mouse to say yes in thirdhand's own window.** A pen or a finger should do as well, but we haven't tried them. No key and no screen reader answers it. Nor do we know whether a click over Remote Desktop counts. For anyone else, each question there ends as a no, and nothing is done. The same goes for thirdhand's settings, so connecting a phone and turning on "Never ask me" need a mouse as well. We mean to close this gap. _Instead:_ have somebody with a mouse connect your phone once. You can then answer there, until thirdhand ends. A rule that allows something, set in PurePoint, doesn't help: on this PC such rules can only forbid more.
- **A question in thirdhand's window ends after 60 seconds**, and nothing is done then. _Instead:_ have the agent try again once you are there.
- **Your phone can answer only while the PC is unlocked and awake.** For web pages its display has to be on as well. _Instead:_ keep it from sleeping and locking by itself while agents work, if where it stands allows that. Whoever is at your PC can use it then.
- **After thirdhand has ended, no phone can answer** until you connect it again at the PC. That is so after an update and a restart of Windows too. "Never ask me" is off then as well.
- **A phone answers for one step at a time.** Each step that asks needs its own yes. _Instead:_ in thirdhand's window on the PC you can allow more at once.
- **While a question is open on your phone, nobody else can ask one**, for up to 10 minutes. Other agents are told to try again. A program that keeps asking can keep the others from it. _Instead:_ the stop ends that.
- **"Never ask me" set in PurePoint doesn't count for thirdhand on Windows.** It has its own, on the PC, and that counts for every program there that uses thirdhand.
- **Where a link leads isn't told.** The question can't name the address, and a rule for a website doesn't stop a link that leads there. _Instead:_ a rule that says Never for a website still keeps the agent from reading or using its pages once it is there.
- **The question about a window for files may not name the website** that asked for the file, if thirdhand didn't see that window open, for example because it was there before the agent began. The question then says that it can't be told. _Instead:_ look at the browser before you say yes, or say no and have the agent open that window anew.

**While you work beside an agent**

- **Keys you type while an agent's app is in front for a moment** can go into that app and do something there. The agent is told and asked to tell you. thirdhand shows you nothing itself, and if it notices such a key only after its last answer and no agent asks about that app again, nobody hears of it. _Instead:_ if letters are missing from what you typed while an agent was working, look at the app it was working in.
- **An agent's window of a browser can come over your window of the same browser.** Your next click then lands in the agent's page. _Instead:_ use another browser than the agent does.
- **After a step in a page's field the cursor stays there.** When you come back to that browser, your next letters can go into that field and not where you had the cursor. _Instead:_ click where you want to write before you type.
- **Your windows can be in another order** after an app was in front for an agent, above all if you have two windows of one app open. A window that a step opens can stay in front of yours.
- **An app can come in front of you by itself** just as you type, as with a message box. A few letters can then go into it before it is sent back, and the agent isn't told of that. In a test in which an app did so again and again it was about 2 letters of 100. We have also seen an app come forward in our tests without knowing why. _Instead:_ look at what you typed if a window came up.
- **A quick click with Shift, Ctrl or Alt held.** If you hold the key for only a moment as you click, while an agent opens a menu, your click can arrive without that key, or not at all. With the key held for 50 ms it arrived without it about 1 time in 400. How often it doesn't arrive we haven't counted. With the key held for 200 ms neither happened in our tests. _Instead:_ look at what is selected, and click again.
- **An app that doesn't hold on to the mouse** can miss that you pressed or let go of a button while an agent opens a menu under the pointer. With a test window made that way it happened in 4 of 360 tries on Server 2025. With one that holds on to it, as real controls do, it was 0 of 360 on each system. _Instead:_ click again.
- **A Store app in full screen** may not count as yours while an agent's app is in front. We haven't measured it. _Instead:_ don't use one in full screen while an agent works.
- **Touch and pen** aren't measured. _Instead:_ use the mouse and the keyboard while an agent works.

**What thirdhand doesn't notice**

- **If you end thirdhand with the Task Manager**, it stops in the middle of what an agent is doing. An app that was in front for the agent can stay there, and what you type next goes into it. The agent may not hear whether its step was done. A browser it was working in can also go on drawing its pages, though they are covered, until thirdhand runs again, which should cost some power. _Instead:_ quit it with `thirdhand quit`.
- **A busy page** can be old for as long as it is busy, also when it is in sight. The agent can then press a button that has just become another one, and **you aren't asked about the one that is really pressed.** _Instead:_ wait until the page reacts again before an agent goes on. For something that matters, press it yourself.
- **A click on a row in a list, table or tree**, on a web page or in an app, is mostly taken for choosing that row and nothing more. If its name is longer than four words, you aren't asked, whatever it says, even "Delete". If the page or app does something at that click, it happens unasked. In a window for opening or saving a file you are asked about each such click. We know this from how thirdhand is built and haven't measured which pages do it. _Instead:_ for a website or an app where that matters, set a rule that says Never for all of it.
- **Arrow keys in a list, table or tree.** In many of them, moving to a row also chooses it. You aren't asked about an arrow key there, nor about Home, End, Page Up or Page Down. We know this too only from how thirdhand is built. _Instead:_ the same, a Never for all of that website or app.
- **Two sorts of windows for files aren't recognised**, and an agent can use them as any other window: very old ones that show plain lists of names, and those that a program makes itself. In the second sort an agent can rename a file if the program lets you do that there. We have measured neither. _Instead:_ choose the file yourself in such a window.
- **Browsers it doesn't know.** It knows Chrome, Edge, Chromium, Brave, Arc, Opera, Vivaldi, Firefox, LibreWolf, Waterfox and Zen. It treats any other as an ordinary app. So you may not be asked before an agent goes to an address there or gives a website a file, and your rules for websites may not hold for either. _Instead:_ don't let agents use such a browser.

**Before this can be published**

- The Task Manager entry is measured (run 52489293615), but true only once the "previews end" change is in.
- A page that the browser made ready before it was shown: the last trial decides whether thirdhand waits 3 seconds after a link (then that is a limit) or not. A tab that the browser had thrown away to save memory isn't measured.
- Keys and a cursor that moves (`pu/cursor-last`): what is left on a busy page, with its number. If a key still lands in a password field, the lead first.
- The Firefox entry is true only once its refusal is in (`pu/firefox-refused`, trial running), together with the page mend.
- The four entries that hold on both systems (a busy page, rows, arrow keys, unknown browsers) are taken over from the Mac's page as far as it goes by the shared engine. The one on clicks in a window for files is 0.3.1's.
- Everything on a locked PC, a screen saver and Windows' own screens is true only with #221. Everything on phones needs their parts, #220 and what comes after it.
- Answering with the keyboard or a screen reader (#59) isn't in the first release. It comes first after it, together with a longer time for a question. What the entry says of phones and of the settings is read from #222 and #223, and true only once they are in.
- That the agent finishes its step first when thirdhand is quit needs #215.
- A quick click with a key held: the plan wants 400 each at 100 and 120 ms counted, and that isn't done. If `pu/keys-told` lands, the agent is told of letters that went into an app that came by itself, and that entry changes.
- Most of the advice after _Instead:_ comes from reading how thirdhand is built. We haven't tried each one.
- The question about other dialogs of a page: whether it names the website isn't measured.
