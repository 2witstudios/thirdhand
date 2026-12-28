# A practice copy of App Store Connect

Submissions can't be repeated at will, and never for practice on the real site. This is the site's behaviour, built by us from Apple's public help pages and API documentation. It has no real account data, none of Apple's code, texts or pictures, and never asks for a password.

`cargo run -p asc -- <name> <log file> [port] [milliseconds]` serves it on this computer only, at `/apps`. Everything a page asks for comes that much later, 700 unless said otherwise.

- **One store.** The pages and the API that the tool `app-store` talks to in its tests show the same account (`src/api/store.rs`). Someone's change on a page is a difference to the tool, and what the tool fills in is on the page.
- **The rules are the site's, not the page's** (`src/site/`). A page that forgets one is refused.
- **It writes down everything it was told**, one line each: `{"at", "app", "what", "control", "value"}`, as the other test apps do. `done` and `refused` are the site's own words and decide whether something happened, also for what is tried while signed out; `person` is what came through `/practice`. The rest is what the page was told or did: `key`, `mouse`, `scroll`, `pressed`, `changed`, `selected`, `attached`, `dialog`, `cancelled`, `front`, `front lost`, `ready`, `loaded`, `read`, `signed out`, and `broken` for a mistake in the page's own scripts. Only looks leave no line of the site's.
- **What isn't the agent's to do** happens with a `POST` to `/practice/…`: `sign-out`, `sign-in`, `agreement-due`, `agreement-signed`, `arrive` (a build), `document-accepted`, `price`, `role` (`admin`, `app-manager` or `developer`, who may do less and less), `beside` (an in-app event in the draft), `reject` (with `texts` only the texts, with `beside` only what is beside the version), `approve`, and `run`, which runs the tool on this account. `GET /practice/log` is the log so far. Nothing on the pages leads there.

| Page | What is hard about it |
|---|---|
| Apps, New App | A menu and a long list that the page draws itself, with only the rows in view; errors at six fields at once |
| Version | Screenshots come later than the page, and files can be chosen or dropped; Save counts, not typing; a dialog before leaving unsaved; build and encryption dialogs that go on by the answer; a list of what is missing |
| App Information | Category, content rights, and the age questions in four steps, saved only at the last |
| App Privacy | Types of data, three questions for each, publishing as its own step whose question doesn't repeat the answers, and a preview that leaves half of them out |
| App Compliance | Statements that only the Account Holder or an Admin can make. The agent leaves them alone |
| App Review | Draft, submit, remove; a thread that comes late and is cut short, a reply with files that can be saved as a draft, sending again |

`walk.py` goes through all of it in a real Chrome without a window, on GitHub's Linux machines. [differences.md](differences.md) lists where this copy isn't like the real site.

`thirdhand.py` does HAND-6.5 on it with thirdhand itself, in a Chrome behind another app, on GitHub's Windows machine and Mac: a new app, the App Privacy answers, a session that ends in the middle, App Review's message and the reply. [needs.json](needs.json) names what can't pass yet and why. As with `../quirks.json`, a check that fails without a line there fails the run, and so does one that passes with one. Nobody is there to say yes, so what the person has to allow is checked to be asked about, and then done in the page as the person would. Last it writes down how big each page is against the engine's limits. That is this copy's size only: the real site is counted at the first look there.

It still drives the prototype, so it starts only by hand (Actions, Proof on the App Store's practice copy). Once the new hands do this walk it goes back on pushes, and `says_which_data_is_collected` has to pass every time: there the prototype now and then refuses the click on "Next" in the dialog, `can't be clicked in the background` (runs [52182741006](https://github.com/2witstudios/thirdhand/actions/runs/52182741006) and [52237358110](https://github.com/2witstudios/thirdhand/actions/runs/52237358110)). It isn't in `needs.json`, because most times it passes.

## Sorting App Review's messages

[messages.json](messages.json) holds twenty invented messages, each with the way that the skill's table gives. To measure the skill, give an agent `skills/app-store/SKILL.md` and the texts without the ways, let it sort them, and compare. It needs a model, so no check runs it.
