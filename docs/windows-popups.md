# Lists and menus on Windows, behind the person

An agent opens a drop-down list or a menu in an app behind the window the person types in. Does the app take their keyboard, or their next click? Measured on GitHub's hosted machines on 2026-12-27. Windows 10 has none; Server 2022 is the nearest to it.

Each cell has the list first, then the menu.

**Plain UI Automation** (`Expand`, or `Invoke` where a menu has no `Expand`), once each. The app came to the front and stayed there. The cell says how many of the person's keys still arrived. Their next click landed in the app every time.

| | Server 2022 | Server 2025 | Windows 11 on ARM |
|---|---|---|---|
| Win32 | 8 of 25, 8 of 29 | 3 of 20, 2 of 62 | 2 of 26, 2 of 63 |
| WinForms | 3 of 21, 3 of 22 | 3 of 19, 3 of 21 | not measured |
| WPF | 4 of 24, 2 of 21 | 3 of 22, 2 of 21 | 2 of 22, 2 of 20 |
| WinUI | 1 of 19, 1 of 19 | 1 of 19, 1 of 18 | 1 of 18, 1 of 17 |
| Electron | 1 of 19, 1 of 18 | 2 of 19, 1 of 18 | 1 of 18, 1 of 18 |
| A page in Chrome | 1 of 19, 2 of 19 | 2 of 16, 2 of 16 | 1 of 15, 1 of 15 |

**thirdhand**, five times each or more. The app never came to the front, and every key arrived. The cell is the longest time, in ms, that the list or menu lay over the person's window before it was put back on its own app. 0 means it was never seen there.

| | Server 2022 | Server 2025 | Windows 11 on ARM |
|---|---|---|---|
| Win32 | 0, 0 | 0, 0 | 0, 0 |
| WinForms | 0, 13 | 0, 10 | 0, 6 |
| WPF | 5, 4 | 4, 4 | 21, 3 |
| WinUI | 0, 0 | 0, 0 | 0, 0 |
| Electron | 0, 7 | 0, 9 | 0, 9 |
| A page in Chrome | 0, 0 | 0, 0 | 0, 0 |

**A click in just that time.** A window of the person's was clicked as soon as a list or menu lay over it, 24 tries for each of the six on both Server 2025 and ARM. The test wants every such click in the person's window, and no command run twice; on ARM, 107 of 108 menu clicks in WinForms and Electron arrived, and at the other one a window of the hosted machine's own most likely lay there ([run](https://github.com/2witstudios/thirdhand/actions/runs/52088458760)). Before that was built, such a click did choose from a menu: Electron's "Refresh" ran twice on Server 2025, in 2 of 6 tries ([run](https://github.com/2witstudios/thirdhand/actions/runs/52075843149)).

How: just before a step that is known to open a list, a menu or a dialog, thirdhand asks Windows to show it each click first. It stops asking once that lies behind, after 500 ms at most. A click that comes while a menu lies there, or up to 100 ms after it was put behind, is taken. Once nothing has moved for 40 ms, it is sent again right after a move that goes nowhere, and stopped and sent once more if the menu comes up again on the way. Without that move Windows can still send it to the menu, although the person's window is on top again.

What the person's button and wheel do while a click is held waits behind it, so all of it arrives whole and in its order: a drag, two clicks, the right button. Two fast clicks, both buttons at once and a drag were tried 764 times in WinForms on both systems: none arrived in part, no command ran twice, and one click of two was lost ([run](https://github.com/2witstudios/thirdhand/actions/runs/52103373780)). The click goes nowhere if the menu isn't gone after 100 ms, if by then an app that thirdhand works in lies there, or if Shift, Ctrl or Alt was let go in between, as that would make it another click. Then its release goes nowhere either.

- A click can still be lost: if the menu comes up once more just as the person's window is about to fetch the click, Windows drops it. That can't be noticed. No part of a click gets lost by itself.
- Only a click of a real mouse is taken. One that another program made up goes on as it came.
- If thirdhand is ended while it holds a click, that click is lost. Windows stops asking it with its end, so the next one arrives.
- If the person's window has administrator's rights and thirdhand doesn't, a click on a menu lying over it is lost: thirdhand keeps it from the menu, and Windows lets it send nothing to that window, though it says it did. A click on that window itself isn't shown to thirdhand and arrives as always ([run 1](https://github.com/2witstudios/thirdhand/actions/runs/52090507838), [run 2](https://github.com/2witstudios/thirdhand/actions/runs/52090746045)).
- The click that is sent again counts as made up. It can't answer thirdhand's own question, and a program that refuses made-up clicks ignores it.
- A click with Shift, Ctrl or Alt held is dropped if the key is let go before the click can be sent again, some 60 ms later. Without the key it would mean something else.
- A dialog that comes by itself is not looked after this way, only put behind.
- Touch and pen are not covered.
- If Windows refuses to show the clicks, the step is done all the same. Nothing says so yet, nor that a click went nowhere.
- thirdhand looks only at where a button goes down or up, and keeps nothing.

For the pointer the asking costs up to 0.05 ms a move. With every core busy, the slowest 5 % of its moves took from 0.10 ms on ARM and 0.17 ms on Server 2025, and from 0.08 and 0.13 ms without it. One move of 3,200 took 20 ms, on Server 2025 with every core busy ([run](https://github.com/2witstudios/thirdhand/actions/runs/52104516679)).

After choosing, thirdhand reads the value again and says so if it isn't the one asked for.

**Open fault, to be fixed before any release: the person's typing can go into the agent's page.** Seen in Chrome on ARM. While an agent fills in a page there and a third program's window comes up by itself, Chrome can get the front for a moment, and the keys the person types then go into the page. It was 21 keys once in 352 tries; since thirdhand waits until a reported change is true, it was 2 and 3 keys in two of about 150 tries ([run](https://github.com/2witstudios/thirdhand/actions/runs/52107953847)). Each time a console of the hosted machine's own had just come up. Why Windows lets Chrome through then isn't known, and we couldn't force it. Every run now counts it: the lines that begin with `KEYS` say how many keys went astray, what came up, and when.

**A click on a menu's shadow** goes to the person's window below: 20 of 20 on Windows 11 on ARM, with WinForms. Server 2025 draws no shadows, so it isn't tested there. The shadow can lie over the person's window for about 110 ms.

**On a busy computer** an app may raise a dialog again long after showing it, and its main window with it. With every core busy, WPF's lay over the person's window for 1.8 s, in 2 of 14 tries on Server 2025. Now that is noticed and put back. `what_an_app_raises_later_goes_back` forces it, and `nor_on_a_busy_computer` tries it under load.

Tries in which a program of the hosted machine's own came to the front are left out: they say nothing about either way.

Runs: [plain](https://github.com/2witstudios/thirdhand/actions/runs/52064709088); thirdhand [1](https://github.com/2witstudios/thirdhand/actions/runs/52065756952), [2](https://github.com/2witstudios/thirdhand/actions/runs/52067275427), [3](https://github.com/2witstudios/thirdhand/actions/runs/52068352867); clicks [4](https://github.com/2witstudios/thirdhand/actions/runs/52072886279); under load [5](https://github.com/2witstudios/thirdhand/actions/runs/52073207804). The code changed a little between them. `nothing_opens_over_the_person` in `app/windows/suite/toolkits.py` checks it with every change on Server 2025 and on ARM.
