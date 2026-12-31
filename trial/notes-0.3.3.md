Third Hand lets an agent, such as Claude Code, use the apps on your computer in the background: it reads their windows as text, clicks, types and chooses, while you go on working in another app. The Mac and Windows versions are made from the same source and carry the same number.

**New in 0.3.3**

- **On a PC, PurePoint can ask you in the agent's chat.** With PurePoint 0.23.1 or later, Third Hand asks you once in its own window whether PurePoint may answer for you. After your yes, questions come in the chat, and PurePoint's level, rules, Always, Never and Never ask me count.
- **A key that lands in the wrong field of a web page is mostly told now.** Before, the agent heard nothing of it. It still isn't told every time: see "Keys on web pages" below.
- **On a Mac, an agent now hears that an app may have saved the old text.** Some apps take a text only once its field is left. After an agent writes in a field outside a web page, it is asked to look at what was saved, not at the field.
- **Installing a newer version on a PC ends the old one**, and says so if it can't. Until now an old one could go on running without a word.
- On a PC, a script that reads what `thirdhand status` says no longer hangs.

**On a Mac**, with macOS 15 or later. In Terminal:

    curl -fsSL https://github.com/2witstudios/thirdhand/releases/latest/download/install.sh | sh

This checks that we signed the app and that Apple checked it, and puts it into Applications. Then its window says what macOS needs you to allow. To give it to Claude Code:

    claude mcp add thirdhand -- /Applications/thirdhand.app/Contents/MacOS/thirdhand mcp

If you have an older version: `/Applications/thirdhand.app/Contents/MacOS/thirdhand update`

**On a PC**, with Windows 11. In PowerShell, without administrator rights:

    irm https://github.com/2witstudios/thirdhand/releases/latest/download/install.ps1 | iex

This downloads the version for your processor and compares it with the release's checksum. That shows a broken download, not who made it. To give it to Claude Code, use the line that it prints at the end. Claude Code then has it in the folder you are in. To have it in all folders, put `-s user` right after `claude mcp add`.

For a newer version, run the same line again. It ends the old one, and says so if it can't. If an agent has no Third Hand after that, start that agent again. There is no `thirdhand update` on Windows yet.

To remove it, first close the agents that use it: while one runs, Windows doesn't let the program be deleted. Then run these in PowerShell:

    claude mcp remove thirdhand
    & "$env:LOCALAPPDATA\Programs\thirdhand\thirdhand.exe" quit
    Start-Sleep 1
    Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\thirdhand"

If the last line says that access is denied, wait a moment and run it once more.

If you added it in PurePoint, take it out there too.

Three things can stay behind. If you let PurePoint answer for you, that yes stays on the PC, and a Third Hand that you install later doesn't ask again. To take it back, press Take off PurePoint in thirdhand's settings before you remove it. If you had stopped agents, a note of that is in the folder `.thirdhand` in your user folder, and a Third Hand that you install later is stopped too. If you used `app-store`, what it kept is in `%LOCALAPPDATA%\app-store\kept`: the texts at Apple that it replaced, so that they can be put back. Delete the note and those texts if you don't want them any more.

**Keys on web pages, on a Mac and on a PC**

If an agent presses a key just as the page moves the cursor, the key can act in another field, a password field too. Return can send a form there, and nobody asks you about that. Third Hand can't prevent it. It mostly tells the agent, but not always. In our tests on Macs, with a page in Chrome made to do this, 437 letters went into a password field. Once the agent wasn't told: it heard only that the key was sent and isn't confirmed, and nothing said that the letter may have gone into a password field. On a PC it can also hear nothing of it, above all if the page is very large or busy for more than a second, or if the PC is slow. While a page is busy, have the agent wait, and for something that matters press the key yourself.

**Please know before you install it on a PC**

- **Don't type in an app while an agent works in it:** a window it opens there can catch your letters, and nobody notices.
- **A key can land in your own window.** If you bring another window to the front just as an agent presses a key, the key can go there. Return can then send what you have written in it. The agent is mostly told, but not always.
- **It isn't signed.** Windows can't tell you who made it. If you download the zip in a browser instead and start the program with a double click, Windows says “Windows protected your PC”, since it doesn't know who made it. The PowerShell line above is the simpler way. If you still want to start that one and got it from this page, press More info, then Run anyway. Started by an agent or from a command line, it can run without that warning.
- **It doesn't run where Smart App Control is on.** Windows blocks it there, and makes no exception for one program. Wait for a signed version, and leave that protection on.
- **Nobody has clicked Allow by hand yet.** Third Hand takes an answer only from a real mouse, finger or pen, so our automatic tests can't try that. The same goes for the click that lets PurePoint answer for you. If Allow does nothing on your PC, the agent isn't allowed anything. Please tell us then.
- **Third Hand's own window needs the mouse.** It can't be answered with the keyboard alone. We don't promise yet that you can answer from a phone when it runs on Windows.
- **Giving a website a file in one step can fail**, above all if you have just used the same browser. No file is given then, the window for files stays open, and the agent is told. Leave that browser alone for 20 seconds, and let the agent cancel that window and try again.

**With PurePoint on Windows**

- **Add thirdhand and allow computer use.** In PurePoint, add thirdhand as a tool that is an MCP server, with what stands after `--` in the installer's last line as its command. Then look at Computer use in PurePoint's settings. If it is **Off**, agents can't use your apps: choose **Ask me first**.
- **Say once that PurePoint may answer for you.** You need PurePoint 0.23.1 or later, installed in its usual folder. If you updated it while it ran, restart it first. The first time an agent there uses thirdhand, thirdhand's own window asks: "Let PurePoint answer for you from now on?" Only a click there counts. Until you say yes, the questions come in that window, each yes there is for one time only, and Never ask me set in PurePoint doesn't count. You can also give that yes in thirdhand's settings, and take it back there. If a click in PurePoint's chat does nothing, take that yes back in thirdhand's settings: then the questions come in Third Hand's own window again.
- **Another program could pass itself off as PurePoint**, as Windows can't tell thirdhand who made either of them. It would have to run with your rights already, and an agent that can run commands does. Such a program could also write down that yes itself, or confirm a phone of its own in PurePoint that then answers. If that worries you, don't let PurePoint answer for you.
- **thirdhand's settings on Windows** open from its icon beside the clock, which Windows may keep under the arrow there. Or run this in PowerShell: `& "$env:LOCALAPPDATA\Programs\thirdhand\thirdhand.exe" settings`

**You stay in charge**

- Third Hand asks you before an agent first uses an app or a website, and before steps that it takes for sending, deleting, buying or publishing, unless you've set it differently. No answer counts as a no. On a PC each yes in Third Hand's own window is for one time only, so you are asked often there.
- Control-Option-Escape on a Mac and Ctrl+Alt+Escape on a PC stop everything that agents do through Third Hand. It goes on only when you say so. If another app has taken that key on a Mac, open Third Hand and press Stop agents. If another app has it on a PC, Third Hand takes Ctrl+Alt+Shift+Escape if it can, and its settings say which way to stop is left. Stop agents in those settings works without the key, and so does this in PowerShell: `& "$env:LOCALAPPDATA\Programs\thirdhand\thirdhand.exe" stop`
- The system's settings and the password managers, terminals and code editors that Third Hand knows are off limits. One that it doesn't know counts as any other app.
- Some steps need the app in front. Third Hand then waits for a pause in what you do, takes the front for a moment and gives it back. If you begin again just then, a key of yours can land in that app or get lost. If Third Hand notices that, or the front couldn't be given back, it tells the agent.

It isn't a sandbox. It goes by the names of buttons and can miss something, and an agent that can also run commands on your computer can do harm without it.

**Known limits**

Please read what it can't do and what it doesn't notice, [on a Mac](https://github.com/2witstudios/thirdhand/blob/v0.3.3/docs/known-limits.md) or [on Windows](https://github.com/2witstudios/thirdhand/blob/v0.3.3/docs/known-limits-windows.md), before you let an agent do something that matters. Web pages work in Safari and Chrome on a Mac, while they are in sight, and in Chrome and Edge on a PC, also behind other windows, while the display is on. In Firefox they don't.

**Answering from an iPhone, for the Mac**

You need PurePoint 0.22.1 or later on the Mac and its iPhone app from build 28 on, with the agent's chat open. Before you leave the Mac, confirm the iPhone once in PurePoint there (Settings › Machines & devices). Until build 28 is out for you, answer at the Mac. PurePoint needs macOS 26.1; on an older one Third Hand asks in its own window.
