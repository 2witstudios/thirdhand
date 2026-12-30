# thirdhand

An MCP server that lets any agent use the apps on your Mac or PC in the background, while you go on working in another one. It reads windows as text through Accessibility, on Windows through UI Automation, and runs a list of steps per call, so a job takes few model turns.

What it can't do and doesn't notice is in the known limits, [for the Mac](docs/known-limits.md) and [for Windows](docs/known-limits-windows.md).

**On a Mac**, with macOS 15 or later:

    curl -fsSL https://github.com/2witstudios/thirdhand/releases/latest/download/install.sh | sh

That looks first whether we signed the app and Apple checked it, and puts it into Applications. Its window then says what macOS needs you to allow, once. The last lines say how to give it to Claude Code:

    claude mcp add thirdhand -- /Applications/thirdhand.app/Contents/MacOS/thirdhand mcp

For the newest version later: `/Applications/thirdhand.app/Contents/MacOS/thirdhand update`

**On a PC**, with Windows 11, in PowerShell, without administrator rights:

    irm https://github.com/2witstudios/thirdhand/releases/latest/download/install.ps1 | iex

The programs for Windows aren't signed yet. The script compares the download with the release's checksum, which shows a broken one and not who made it. If you download the zip in a browser instead and start it with a double click, Windows says "Windows protected your PC", and "More info" there leads to "Run anyway". Where Smart App Control is on, Windows blocks thirdhand, and it lets nobody make an exception for one program: wait for a signed version, and leave that protection on. The script's last line says how to give thirdhand to Claude Code. For the newest version later, let no agent work, run `& "$env:LOCALAPPDATA\Programs\thirdhand\thirdhand.exe" quit`, then the script, then that `quit` once more. Otherwise the old version can go on running, and nothing tells you.

To remove it, close the agents that use it, as Windows holds the file as long as one does. Then:

    claude mcp remove thirdhand
    & "$env:LOCALAPPDATA\Programs\thirdhand\thirdhand.exe" quit
    Start-Sleep 1
    Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\thirdhand"

If you had stopped agents, a note of that stays in `.thirdhand` in your user folder, and a thirdhand that you install later is stopped too. Delete it if you don't want that.

To build the Mac's app yourself, signed for nobody, with Xcode's command line tools and Rust: `app/mac/bundle/build.sh out && app/mac/bundle/sign.sh out/thirdhand.app -`. macOS may then ask for the permission again after each build.

## How it fits together

One background process speaks MCP with all agents. On a Mac it is a small signed app that holds the Accessibility permission, on `~/.thirdhand/thirdhand.sock`; on a PC it is a program on a named pipe. Only your user can open either. `thirdhand mcp` joins an agent's stdin and stdout to it. A host such as PurePoint can connect to it directly: it is the same newline-delimited JSON-RPC. Protocol 2026-07-28 and the older `initialize` versions both work.

## Contract

- `look {app?, file?, filter?}`: a window as text, opening the app if needed. Without `app`, the running apps.
- `act {app, steps}`: steps in order, stopping at the first failure, then the window as it is afterwards. A step is `{do, target, text?, seconds?, risky?}`; `do` is click, open, type, choose, menu, press, wait or front.
- The app stays behind the one you are using. Some steps work only from the front: they wait for a pause in what you do, take the front for a moment and give it back.
- In the Mac's window for choosing a file, `choose` on its Open button takes the file's full path. It opens only that very file, told by its number on the disk, and works from behind. Names in that window are never written to.
- Window text comes inside `<window>`, marked as the app's words and not the user's.
- Cancelling a request, or disconnecting, stops it before the next step.

## Safety

- **You decide** on steps that send, delete, buy or publish. That covers button names in several languages, vague buttons such as OK when the window talks of deleting, shortcuts and Return that amount to the same thing, going to an address in a browser, opening files in Finder or the Explorer, and anything the agent marks as risky. No answer in time is a no.
- **Off limits:** password managers, terminals, script and code editors, the system's settings, apps where you approve what agents do (Claude, ChatGPT, Codex, PurePoint), and on a Mac apps outside the Applications folders that aren't already running. It goes by a list of names, so an app that isn't on it counts as any other.
- **Stop key:** ctrl+option+escape on a Mac, ctrl+alt+escape on a PC. If another app has that one, thirdhand takes ctrl+alt+shift+escape if it can, and its settings say which way to stop is left.

It is not a sandbox. Name-based checks can miss things, and an agent that also has a shell can do harm without thirdhand, or remove its stop file. A host has to guard those.

## Tests

A push that changes what they test runs the suites on GitHub's hosted machines, with macOS 15 and 26 and Windows: `bench/test.py` (apps), `bench/typing.py` (someone types while an agent works), `bench/web/test.py` (a page in Chrome) and, on Windows, `bench/quick.py`. A failed one leaves its log, thirdhand's own record and pictures of the hosted screen with the run.

They open windows, take the front and end TextEdit and Calculator, so on any other machine they refuse to start unless given `--nobody-here`. No question to the person can be answered yes in them. `bench/goal.py` and `bench/web/goal.py` time Claude on whole jobs.

`./check.sh` runs what CI checks on the new code in `crates/`. Before a push that touches the server, the engine or the hands, run `./check.sh windows`: it finds what no longer compiles for Windows, from any computer, once `rustup target add x86_64-pc-windows-msvc` is done.

## License

MIT
