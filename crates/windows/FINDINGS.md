# Findings: the Windows hands

What was learned while building them, on GitHub's hosted machines (Windows Server 2025, and Windows 11 on ARM) unless it says otherwise. The prototype's own findings are in `windows/FINDINGS.md`.

**[M]** measured, **[G]** a guess that nothing here has tested yet.

## Reading

- 2026-12-26 [M] **A read has to happen on another thread.** An app can stop answering halfway through, and UI Automation then holds its caller for more than a second. The thread that waits can give up in time.
- 2026-12-26 [M] **An app that closes one of its windows looks like one that hangs.** Asked in that moment, a pop-up's list fails at once with the same error. A choice then failed with "the app doesn't answer" (1 of 30 in a page), and an answer came before the next page did. We ask again for up to half a second and see whether the window is gone.
- 2026-12-26 [M] **What was left out of a read can cost more than reading it.** Rows out of view are taken as they were. A row that had just been clicked was among them, so it never showed as selected, and the engine waited a second for each. Rows that are selected or were just used are always read again.
- 2026-12-26 [M] Which button Return presses isn't worth asking for with every read: it adds a quarter to each. It is asked just before Return is pressed, and Return is refused if the answer isn't what was judged.

## Acting

- 2026-12-26 [M] **Selecting a tab or a list box row through UI Automation shows it and doesn't tell the app.** A click sent to the window does both. The rows of the system's list view tell their app whoever selects them.
- 2026-12-26 [M] **An option chosen through UI Automation leaves its list open.** We close it, except for lists a page draws itself: the page closes those a moment later, and closing them first opens them again.
- 2026-12-26 [M] Windows 11's Notepad has no menu that can be read without opening it. It can be opened, read and closed from behind.
- 2026-12-26 [M] Nothing in the system says which file a window shows. Files opened through thirdhand are remembered, so a save can be proved for them. Notepad for Windows 11 doesn't have the file on its command line.
- 2026-12-26 [M] A Store app's name in the system is written one way in the Start menu and another by the running app: they differ in upper and lower case. Notepad's saves worked and couldn't be proved until that was allowed for.
- 2026-12-26 [M] That Notepad saved with its menu and shortcut while it was in front for 0.05 s at most.
- 2026-12-26 [M] **A list box row out of view was the one false `confirmed` found so far.** The Proof lane saw it in the prototype. Its row can't be clicked, the select that was used instead isn't told to the app, and the answer said it was. Now it is scrolled to and clicked.
- 2026-12-26 [M] **Opening a Store app gives it the front,** and Notepad kept it for 8 s. We hold on to which window had it and give it back.
- 2026-12-26 [M] **A row its list hasn't built yet (WPF, WinUI) says it is disabled.** It only can't say yet. It is asked again once it is built, which clicking it does.
- 2026-12-26 [M] **Reading a menu can bring its app forward.** WinUI's window came to the front as its menu was opened to be read, and stayed there for 2 s.
- 2026-12-26 [M] **A WinForms dialog comes forward for 5 to 11 ms, and a WPF file dialog once for 22 ms,** until we give the front back. A key pressed just then would go to it.
- 2026-12-26 [M] **Windows can't be asked to keep apps back.** `LockSetForegroundWindow` was refused in 132 of 149 steps, also when joined to the thread in front: only the app in front may call it. It would hold back the person's own apps too. Tried and taken out.
- 2026-12-26 [M] The first menu of Windows 11's Notepad took longer than 1.5 s on the ARM machine, and nothing in it answered meanwhile. The next was quick.
- 2026-12-26 [M] On a fresh machine OneDrive greets the person with a window that takes the front, some time after the start. Tests close it first.

## Pages in Chrome

- 2026-12-26 [M] **A page that was minimised still says what has its focus, and takes no keys.** The text typed was lost without an error. The focus has to be given again after the window is put back.
- 2026-12-26 [M] An emptied rich text box holds one line break.
- 2026-12-26 [M] Choosing in a page's drop-down took 1.2 s while its list was left open, and takes 0.2 s when we close it.

## Where a page's address is

Notes for a later step (HAND-2.8); nothing uses them yet. Measured in Chrome and Electron on both machines with a page that goes through frames and redirects by itself: [run 52053244334](https://github.com/2witstudios/thirdhand/actions/runs/52053244334).

- 2026-12-26 [M] **The Value of the Document element is the page's whole address,** with path, query and fragment. Chrome's address bar leaves out `http://`, so it is no substitute, and Electron has none.
- 2026-12-26 [M] **Each frame has a Document of its own with its own address,** also when it comes from another site or sits in another frame. In Chrome each is wrapped in an outer Document that is named after the frame's title and has an empty Value. Electron has no such wrapper. So a control's address is that of the nearest Document around it whose Value isn't empty; but while a frame loads there is only the wrapper, and going further out would then give the outer page's address.
- 2026-12-26 [M] **Some frames don't say whose they are.** `srcdoc` gives `about:srcdoc`, an empty frame `about:blank`, and `data:` the whole text of the page. A `blob:` address has the website inside it. A sandboxed frame gives its ordinary address and nothing that says it is sandboxed.
- 2026-12-26 [M] **During a redirect the old page and its address stay,** through every step on the way, until the new page begins. Then there is no Document for a while (1.2 s, as long as the test page held back its second half), and then the new one with its final address. No look showed the controls of one page under the address of another. The addresses on the way are never seen.
- 2026-12-26 [M] **`history.pushState` changes the address late here.** The address bar had it at once, the Document only 4.4 to 5.2 s later, when something else on the page changed. The website can't change that way, only the path.
- 2026-12-26 [M] A page that can't be reached gives `chrome-error://chromewebdata/`, and names the website only in its title.
- 2026-12-26 [M] **A name and password in an address stay in it** (`http://name:password@host`), though Chrome's address bar leaves them out ([run 52053753381](https://github.com/2witstudios/thirdhand/actions/runs/52053753381)). `look` shows a page's address, so it shows them too.
