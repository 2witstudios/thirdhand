# thirdhand

An MCP server that lets any agent use this Mac's apps in the background, without moving your pointer. It reads windows as text through Accessibility and runs a list of steps per call, so a job takes few model turns.

Early: macOS 14 or later, built from source with Xcode's command line tools. A Windows version is being written. Chrome's pages work on our test page and are untried on real sites. It can't yet send pictures of a window, upload files, scroll or drag, and the approval dialog's Allow button hasn't been tested by a person.

    git clone https://github.com/2witstudios/thirdhand && cd thirdhand
    ./build.sh
    build/thirdhand.app/Contents/MacOS/thirdhand setup     # once: allow Accessibility
    claude mcp add thirdhand -- "$PWD/build/thirdhand.app/Contents/MacOS/thirdhand" mcp

`build.sh` signs with a Developer ID certificate. Set `SIGN_IDENTITY` to another one of yours; with `SIGN_IDENTITY=-` it isn't tied to a signer, so macOS may ask for the permission again after each build.

## How it fits together

A small signed background app holds the Accessibility permission and speaks MCP on `~/.thirdhand/thirdhand.sock`, which only your user can open. `thirdhand mcp` joins an agent's stdin and stdout to that socket. A host such as PurePoint can connect to the socket directly: it is the same newline-delimited JSON-RPC. Protocol 2026-07-28 and the older `initialize` versions both work.

## Contract

- `look {app?, file?, filter?}`: a window as text, opening the app if needed. Without `app`, the running apps.
- `act {app, steps}`: steps in order, stopping at the first failure, then the window as it is afterwards. A step is `{do, target, text?, seconds?, risky?}`; `do` is click, open, type, choose, menu, press, wait or front.
- The app stays behind the one you are using. Some apps save only from the front: that waits for a pause in your typing, takes about a second, and gives the front back.
- In the Mac's window for choosing a file, `choose` on its Open button takes the file's full path. It opens only that very file, told by its number on the disk, and works from behind. Names in that window are never written to.
- Window text comes inside `<window>`, marked as the app's words and not the user's.
- Cancelling a request, or disconnecting, stops it before the next step.

## Safety

- **You decide** on steps that send, delete, buy or publish. That covers button names in several languages, vague buttons such as OK when the window talks of deleting, shortcuts and Return that amount to the same thing, going to an address in a browser, opening files in Finder, and anything the agent marks as risky. No answer in a minute is a no.
- **Off limits:** password managers, terminals, script and code editors, System Settings, apps where you approve what agents do (Claude, ChatGPT, Codex, PurePoint), and apps outside the Applications folders that aren't already running.
- **Stop key:** ctrl+option+escape.

It is not a sandbox. Name-based checks can miss things, and an agent that also has a shell can do harm without thirdhand, or remove its stop file. A host has to guard those.

## Tests

A push that changes what they test runs the suites on GitHub's hosted machines, with macOS 15 and 26 and Windows: `bench/test.py` (apps), `bench/typing.py` (someone types while an agent works), `bench/web/test.py` (a page in Chrome) and, on Windows, `bench/quick.py`. A failed one leaves its log, thirdhand's own record and pictures of the hosted screen with the run.

They open windows, take the front and end TextEdit and Calculator, so on any other machine they refuse to start unless given `--nobody-here`. No question to the person can be answered yes in them. `bench/goal.py` and `bench/web/goal.py` time Claude on whole jobs.

`./check.sh` runs what CI checks on the new code in `crates/`. Before a push that touches the server, the engine or the hands, run `./check.sh windows`: it finds what no longer compiles for Windows, from any computer, once `rustup target add x86_64-pc-windows-msvc` is done.

## License

MIT
