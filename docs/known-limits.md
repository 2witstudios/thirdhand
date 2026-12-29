# Known limits of thirdhand 0.3.0

Where thirdhand can tell that what it sees of a page may be out of date, it does nothing there, and the agent hears why. Please read the second part above all: what is in it, thirdhand doesn't notice, so nothing is refused and nobody asks you.

**Web pages it doesn't use**

- **The page has to be in sight.** If the browser's window is minimised or wholly behind others, or the display is off, the agent can't read the page or use anything in it: the browser may still be showing thirdhand an old state of it. It can't reload the page, leave it or close it either, since what you typed there could be lost. _Instead:_ leave a corner of the browser's window in view, with the display on. If other windows cover it, the agent can also bring it to the front itself, where you allow that. You can work in another window meanwhile.
- **A clear window counts as one that covers.** Some apps lay a see-through window over the whole screen, for example to dim it or to draw on it. The agent then hears that the page isn't drawn, though you see it. _Instead:_ quit that app while an agent works in a page.
- **Firefox:** pages can't be read or used. The agent can open a tab or change to another one there, and little else. _Instead:_ use Safari or Chrome.
- **Web pages inside other apps**, such as a message in Mail, are mostly not read or used. The rest of the app works. Apps that are web pages all through, such as Slack, are used while their window is in sight. _Instead:_ open the page in Safari or Chrome, or do that part yourself.

**What thirdhand doesn't notice**

- **A busy page that has just come back in sight** can still be old for as long as it is busy. The agent could then press a button that has just become another one. In our tests with Chrome that happened every time a page was busy just then. _Instead:_ after you bring a page back, wait until it reacts again before an agent goes on with something that matters.
- **Changing tabs and following links** wasn't measured. We don't know whether a page can be old for a moment right after either. _Instead:_ for something that matters, have the agent wait a few seconds and then look at the page again.
- **Files that are pasted.** An agent can copy a file, in Finder above all, and paste it into a page. The website then has the file, and you aren't asked as you are when it is chosen with the page's own button. A file you copied yourself can be pasted like that too. A later version will refuse this. _Until then:_ give an agent only Finder or only the browser, not both, and copy something else once you are done with a file.
- **Browsers it doesn't know.** It knows Safari, Chrome, Chromium, Edge, Brave, Arc, Opera, Vivaldi, Firefox and Zen. It treats any other as an ordinary app. So you may not be asked before an agent goes to an address there or gives a website a file, and your rules for websites may not hold for either. _Instead:_ don't let agents use such a browser.
- **The Services menu** can hand a selected file or text to another app or a website. You are asked only if the item's name says that it sends something. _Instead:_ turn off the services you don't use, in System Settings > Keyboard > Keyboard Shortcuts > Services.
- **Websites installed as apps** can open files. If an agent opens a file with one ("Open With"), thirdhand doesn't ask you whether that website may have it. The browser itself should ask the first time. _Instead:_ say no there, or don't let such an app open files.
