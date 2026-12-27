# Findings (macOS prototype)

Measured on one Mac with Claude Sonnet 5.6 on 2026-12-25 unless marked as a guess. These are our own test apps, so the numbers show progress, not standing against other tools.

| Job | Before | After |
|---|---|---|
| Mark 4 of 60 look-alike orders | 64.5 s, 31 turns | 10.0 s, 4 turns |
| Six settings over three tabs | 35.6 s, 13–19 turns | 12.1 s, 6–8 turns |
| Add six contacts, one refused | 21.9 s, 9–10 turns, 1 of 2 right | 18.1 s, 5 turns, 3 of 3 right |

Before: 2 runs each. After: 3 runs each.

- **Show whole lists, not the visible part.** The agent paged through 60 rows with about 170 key presses a run.
- **Reading costs about 1 ms per element.** Re-reading a 60-row table between steps made 8 clicks take 32 s; re-reading only visible rows, 1.5 s.
- **Say what happened between steps.** An error that came and went inside a batch was typed over, and caused the only wrong result.
- **A wait should end when the app has answered with something else,** not at its time limit.
- **Set values outright.** Without a way to set a slider, the agent spent about ten turns on arrow keys.
- **An app just sent to the background still calls its menu items enabled for up to a second or so, and ignores them.** Saves were lost silently.
- **A question on screen stops every other app coming forward,** so one agent's approval blocks the others' saves. Another reason to ask somewhere else.
- **Asked to mark risky steps, the model over-marks** (2 of 3 runs, an ordinary button) until told when not to.
- **Let steps name controls that aren't on screen yet.** The settings job went from 6–8 turns and about 12 s (6 runs) to 6 turns and 9 s (4 runs).
- **Show settings left behind on other tabs.** On Windows this cut the reopening of tabs to check (8 turns to 6 in 6 of 8 runs). On the Mac the time didn't change (6 turns and 9 s, 5 runs).
- **Offered a way to the front, the model takes it when a step fails.** On a real site it brought Chrome forward and then waited 25 s there. The front is now given back before any wait.
- **A pop-up shows its new value about 180 ms before its menu has closed, and a choice made in between is lost.** 6 of 30 quick choices went missing while the answer said ok. Waiting for the menu to go: 0 of 30, at about 0.5 s a choice instead of 0.3.
- **Never in front, checked:** sampled through the whole suite, only TextEdit came forward, for its saves.

## Hosted Macs

- **2026-12-27: `open` waits for as long as macOS has a question about the app.** GitHub's image has a Chrome marked as downloaded, so the first launch asked "Are you sure you want to open it?" and the suite hung until it was cancelled. `look` opens apps the same way, so a newly downloaded app would hold up an agent's call just as long [guess: not tried].
- **2026-12-27: while macOS has a question on the screen, no app can be brought forward.** It asked whether "Python" may find devices on local networks, because of the small server our test page comes from [guess: it looks up the computer's name as it starts]. After that, 24 of 24 saves that need the front failed with "macOS didn't bring the app forward" (macOS 26.7). The answers were right not to claim the save, and could say that a question is in the way.
- **A Chrome just started there takes more than 4 s to show its page,** the longest we waited. The answer then had the address bar and no page, and didn't say so. We now wait up to 10 s, and go on as soon as the page is there.

## The front on macOS 26

Measured on hosted macOS 26.7 on 2026-12-27, judged by the window server.

- **Setting `AXFrontmost` on a Finder without a window says it worked and does nothing.** Finder without a window: 0 of 10. With one: 10 of 10. `NSRunningApplication.activate` worked both times, 10 of 10, in at most 60 ms. TextEdit had kept the front for up to 5.7 s because of this.
- **`open -g` doesn't keep TextEdit behind.** Not running before, it came forward by itself 12 of 12 times, 160 to 290 ms after the command, with a file or without. `NSWorkspace` with `activates = false` didn't stop it either (6 of 6), with Finder in front. With a test app of ours in front it stayed behind, in one try. What decides it isn't known.
- **An answer isn't proof.** Others report `activate` ignored on macOS 27 as well, so read who is in front afterwards.

## Web pages in Chrome

Tried on one page of our own, in a Chrome with an empty profile behind another app. No real site yet.

- **Chrome shows no page until asked** through `AXEnhancedUserInterface`; the one Electron listens to does nothing. The page then takes about 2.3 s, once per run of Chrome. After that a read of 40 lines takes about 40 ms, controls out of view included.
- **A rich text box shows a value it is given and doesn't tell its page.** The window looked right and the saved draft was empty. Key presses sent to Chrome do tell it, also from behind. Chrome drops them for emoji, so then the value is set and a space typed and taken back. Editors that keep their own copy of the text may still miss that [guess].
- **A page's drop-down lists only the chosen option until it is opened,** and its own lists call their options plain text.
- **What the page can see:** trusted mouse events at the middle of the control, no `navigator.webdriver`. No pointer movement beforehand, and no key presses for ordinary fields, as with a screen reader.
- **"Add for Review" wasn't asked about.** Now it is, as are buttons that upload, distribute, release, approve or activate.
- A model filled in the page and saved it, right 3 of 3: 10.4, 15.7 and 26.5 s, 5 to 8 turns. The three ran side by side.

## What browsers say a page's address is

Measured on 2026-12-27 on hosted machines, on pages of our own at `localhost` (site A) and `127.0.0.1` (site B): Chrome, Edge and Firefox on Windows Server 2025, Chrome on macOS 26. MACS-PENDING. The address is what the browser itself keeps for accessibility: the document's value on Windows, the web area's `AXURL` on a Mac. `proof/addresses` asks again.

| What is shown | Chrome and Edge | Firefox (Windows) |
|---|---|---|
| a host with a dot at its end | kept: `http://localhost.:…/plain` | the same |
| a page's source (view-source) | **the page's plain `http://` address**; only the address bar says `view-source:` | `view-source:http://…` |
| a blob page | `blob:http://localhost:…/…` | **empty** |
| a page of `data:` | `data:text/html,…` | not opened when handed over at the start |
| a frame of `data:` | `data:text/html,…` | empty |
| a `filesystem:` page or frame | never there: the browser refuses to show it | not tried |
| reader view | Edge: `read://http_localhost_…/?url=…`, twice, one in the other. Chrome: not tried | `about:reader?url=…` |
| developer tools beside the page | a second document, `devtools://devtools/…`, listed before the page's own. Neither is inside the other | two more documents with an empty address |
| a frame at `about:blank`: empty from the start, written by A, or sent there and written by B | `about:blank` for all three | the same |
| `about:srcdoc` | `about:srcdoc` | the same |
| a frame of another site | that site's address | the same |
| `prompt()` | a field outside every page, in a window named "localhost:… says". **Its name is the page's own text** | a field outside every page, with the same name |

- **On Windows, Chrome and Edge have every frame twice:** a document with an empty address and the frame's title, and in it the document with the address. On a Mac there is only the second. Taken as a page of its own, the empty one would make any page with a frame one that can't be told.
- **`about:blank` doesn't say whose it is.** B's text and field in a frame that B had sent there looked just like A's.
- **While a `prompt()` is open on Windows, Chrome and Edge show no page at all;** it was there until then. Firefox, and Chrome on a Mac, still show it.
- **While a page redirects from A to B, the record keeps A's address together with A's content** until B's page is there, and then changes both. In Chrome on Windows the title and the address bar were already B's 76 ms before the record; in Edge the record had no page for 119 ms. So the address and the control have to come from the same read.
- **Firefox keeps a second document, `about:newtab`, beside the page,** though no such tab is shown.

Open: file uploads, frames, real sites, apps that show nothing to accessibility, real third-party apps, other models on the hard jobs, hostile text, and the same jobs with other tools.
