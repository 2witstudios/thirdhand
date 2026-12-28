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
- A click with Shift, Ctrl or Alt held is dropped if the key is let go before the click can be sent again, some 60 ms later. Without the key it would mean something else. With the key held 100 ms or longer none of 657 was dropped; at 70 ms it was 17 of 72, at 50 ms 57 of 72 ([run](https://github.com/2witstudios/thirdhand/actions/runs/52199780143), [run](https://github.com/2witstudios/thirdhand/actions/runs/52199208983)). If the key goes up in the last 1 to 3 ms before the click arrives, the click can still come without it.
- A dialog that comes by itself is not looked after this way, only put behind.
- Touch and pen are not covered.
- If Windows refuses to show the clicks, the step is done all the same. Nothing says so yet, nor that a click went nowhere.
- thirdhand looks only at where a button goes down or up, and keeps nothing.

For the pointer the asking costs up to 0.05 ms a move. With every core busy, the slowest 5 % of its moves took from 0.10 ms on ARM and 0.17 ms on Server 2025, and from 0.08 and 0.13 ms without it. One move of 3,200 took 20 ms, on Server 2025 with every core busy ([run](https://github.com/2witstudios/thirdhand/actions/runs/52104516679)).

After choosing, thirdhand reads the value again and says so if it isn't the one asked for.

**Whose list it is.** Some apps and many pages show a list somewhere else than in its control. thirdhand takes it for that control's options only if the page links the two (`aria-controls`), or if it is a new list, nothing else was done in that app since the control was opened, and no other control was still waiting for its list. The person's keys and clicks in that app count from 2 s before, so in a page thirdhand waits until those are over before it opens a list that doesn't say whose it is. If they go on, nothing is opened, and the step says "the person is busy in this browser, and nobody could tell whose list comes". The agent tries again a little later. A real drop-down has its options inside, so it doesn't wait. What an agent did just before does not: if a button brings its list late, and a control without a link is opened meanwhile, that list can be taken for the control's. So wait for the button's list first. If thirdhand can't tell, it offers no options. What an agent does then:
- "nobody can tell which options are its": choose again, with nothing in between. What was left open by thirdhand has been closed, if it could be. If a list doesn't close, the step says so. It can be the pop-up's own: look, and *click* the row that is wanted. The question about that click names the row, not the pop-up.
- A list that only comes once something is typed in the pop-up, as in one with a search field: open the pop-up, type, look, and *click* the row that comes. `choose` doesn't find it. The question about that click names the row, not the pop-up it is in.
- If the pop-up shows a list as soon as it opens, `choose` from that. Typing in its search field doesn't work then: thirdhand closes a list it has opened before it does something else, and the field goes with it.

**How a list is closed.** First the pop-up is told to close. If a page's list is still there 150 ms later, the page gets one Escape, for that pop-up alone. Nobody is asked about it, so it isn't sent where it could do more than close a list:
- if the pop-up can be typed in, or something inside it, since Escape may empty it;
- if there is a dialog in that window, since Escape may close that with what was filled in;
- if the person has that browser window in front, since they may be typing there. That is asked last, right before the key: a click of theirs in the few milliseconds it still takes isn't seen;
- if the pop-up didn't take the page's focus or has lost it again, or its list has closed by then.

If any of that can't be told, it isn't sent either. The list then stays open: a nuisance, where a closed dialog would be lost work. The answer shows its options in the window; the receipt doesn't say yet that it is still open. What an agent and the person should know:
- **A list whose options come later than anybody waits stays open.**
- **In a browser window that the person has in front, opening a page's list takes their cursor.** Their next Space or Return can press the pop-up. The same goes for typing into a field there. So don't work in the window they are in.
- **A list that the person opened** on the same pop-up the agent chooses from is closed too, also if the step fails.
- What a page shows over itself without calling it a dialog can't be told from the rest. An Escape may close that.

**The person's typing could go into the agent's page,** in Chrome. Once it was 21 keys. Windows lets an app that has just been in front come forward again until the person's next key or click, and Chrome does so when its page is given the keyboard. So if another window had taken the front by itself in between, Chrome took it away, and the next keys went into the page. thirdhand now takes that right back before it works in an app. Forced, Chrome came forward in 10 of 10 tries before and in 0 of 10 on ARM now ([run](https://github.com/2witstudios/thirdhand/actions/runs/52131368745)). `beside.py` forces it with every change to the Windows hands, and the lines that begin with `KEYS` count every key that goes astray.

**A click on a menu's shadow** goes to the person's window below: 20 of 20 on Windows 11 on ARM, with WinForms. Server 2025 draws no shadows, so it isn't tested there. The shadow can lie over the person's window for about 110 ms.

**On a busy computer** an app may raise a dialog again long after showing it, and its main window with it. With every core busy, WPF's lay over the person's window for 1.8 s, in 2 of 14 tries on Server 2025. Now that is noticed and put back. `what_an_app_raises_later_goes_back` forces it, and `nor_on_a_busy_computer` tries it under load.

Tries in which a program of the hosted machine's own came to the front are left out: they say nothing about either way.

Runs: [plain](https://github.com/2witstudios/thirdhand/actions/runs/52064709088); thirdhand [1](https://github.com/2witstudios/thirdhand/actions/runs/52065756952), [2](https://github.com/2witstudios/thirdhand/actions/runs/52067275427), [3](https://github.com/2witstudios/thirdhand/actions/runs/52068352867); clicks [4](https://github.com/2witstudios/thirdhand/actions/runs/52072886279); under load [5](https://github.com/2witstudios/thirdhand/actions/runs/52073207804). The code changed a little between them. `nothing_opens_over_the_person` in `app/windows/suite/toolkits.py` checks it with every change on Server 2025 and on ARM.
