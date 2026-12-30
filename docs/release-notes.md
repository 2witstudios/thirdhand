Third Hand lets any agent use the apps on your computer in the background, over MCP. From this version on it is for Windows, too.

**On a Mac**, with macOS 15 or later:

    curl -fsSL https://github.com/2witstudios/thirdhand/releases/latest/download/install.sh | sh

To answer from an iPhone you need PurePoint 0.22.1 or later on the Mac and its iPhone app from build 28 on, with the agent's chat open. Before you leave the Mac, confirm the iPhone once in PurePoint there (Settings › Machines & devices). PurePoint needs macOS 26.1; on an older one Third Hand asks in its own window.

**On a PC**, with Windows 11, in PowerShell, without administrator rights:

    irm https://github.com/2witstudios/thirdhand/releases/latest/download/install.ps1 | iex

- **The programs for Windows aren't signed yet.** If you download the zip in a browser, Windows warns you before the first start.
- **Where Smart App Control is on, Windows blocks them**, and it lets nobody make an exception for one program. Wait for a signed version, and leave that protection on.
- For a newer version, run the same line again.

What it can't do and doesn't notice: [on a Mac](https://github.com/2witstudios/thirdhand/blob/main/docs/known-limits.md) and [on Windows](https://github.com/2witstudios/thirdhand/blob/main/docs/known-limits-windows.md).
