# Known limits of thirdhand 0.3.0

Where thirdhand can't be sure that what it sees of a page is up to date, it does nothing there, and the agent hears why. Please read the second part above all: what is in it, thirdhand doesn't notice, so nothing is refused and nobody asks you.

**Web pages**

- **The page has to be in sight.** If the browser's window is minimised or wholly behind others, or the display is off, the agent can't read the page or use anything in it: the browser may still be showing thirdhand an old state of it. _Instead:_ leave a corner of the page's window in view, with the display on. If other windows cover it, the agent can also bring it to the front itself, where you allow that. You can work in another window meanwhile.
- **A busy page that has just come back in sight** can still be old for a moment, and thirdhand doesn't notice. The agent could then press a button that has just become another one. _Instead:_ give a page a few seconds after you bring it back, before an agent goes on with something that matters.
- **Changing tabs and following links** wasn't measured. We don't know whether a page can be old for a moment right after either. _Instead:_ for something that matters, have the agent look at the page again first.
- **Firefox:** pages can't be read or used, only the browser's own bar and buttons. _Instead:_ use Safari or Chrome.
- **Web pages inside other apps**, such as a message in Mail, are often not read or used. The rest of the app works. Apps built on Electron are used while their window is in sight. _Instead:_ open the page in Safari or Chrome, or do that part yourself.

**What thirdhand doesn't notice**

- **Files that are pasted.** An agent that may use both Finder and your browser can copy a file and paste it into a page. The website then has the file, and you aren't asked as you are when it is chosen with the page's own button. A file you copied yourself can be pasted like that too. From 0.3.1 on you will be asked. _Until then:_ give an agent only Finder or only the browser, not both, and copy something else once you are done with a file.
- **Browsers it doesn't know.** It knows Safari, Chrome, Chromium, Edge, Brave, Arc, Opera, Vivaldi, Firefox and Zen. It treats any other as an ordinary app. So you may not be asked before an agent goes to an address there or gives a website a file, and your rules for websites may not hold for either. _Instead:_ don't let agents use such a browser.
- **The Services menu** can hand a selected file or text to another app or a website. You are asked only if the item's name says that it sends something. _Instead:_ turn off the services you don't use, in System Settings > Keyboard > Keyboard Shortcuts > Services.
- **Websites installed as apps** can open files. If an agent opens a file with one ("Open With"), thirdhand doesn't ask you whether that website may have it. The browser itself asks the first time. _Instead:_ say no there, or don't let such an app open files.
