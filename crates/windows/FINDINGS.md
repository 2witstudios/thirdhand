# Findings: the Windows hands

What was learned while building them, on GitHub's hosted machines (Windows Server 2025, and Windows 11 on ARM) unless it says otherwise. The prototype's own findings are in `windows/FINDINGS.md`.

**[M]** measured, **[G]** a guess that nothing here has tested yet.

## Reading

- 2026-12-26 [M] **A read has to happen on another thread.** An app can stop answering halfway through, and UI Automation then holds its caller for more than a second. The thread that waits can give up in time.
- 2026-12-26 [M] **An app that closes one of its windows looks like one that hangs.** Asked in that moment, a pop-up's list fails at once with the same error. A choice then failed with "the app doesn't answer" (1 of 30 in a page), and an answer came before the next page did. We ask again for a tenth of a second and see whether the window is gone.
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

## Pages in Chrome

- 2026-12-26 [M] **A page that was minimised still says what has its focus, and takes no keys.** The text typed was lost without an error. The focus has to be given again after the window is put back.
- 2026-12-26 [M] An emptied rich text box holds one line break.
- 2026-12-26 [M] Choosing in a page's drop-down took 1.2 s while its list was left open, and takes 0.2 s when we close it.
