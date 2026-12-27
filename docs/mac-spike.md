# Rust or Swift for the Mac hands: what the spike measured

**Rust.** It reads an app as fast as Swift does, hears the same events, and needs a little over half of Swift's own processor time. No number speaks against it. One is open that could: the slowest first reads of an app on macOS 26.

Measured on GitHub's hosted Macs, macOS 15.8.3 and 26, with the same calls in the same order in both languages. Runs [52047227839](https://github.com/2witstudios/thirdhand/actions/runs/52047227839) (first) and [52052297369](https://github.com/2witstudios/thirdhand/actions/runs/52052297369) (second, marked ²). The first run's jobs ended as failed, because Chrome didn't open and memory on macOS 26 ran out of time; the second run did Chrome. The code is on the branch `pu/mac-spike`, which is not merged.

## Speed

Rust's time divided by Swift's, with the 95% range. Below 1, Rust is faster. "Open" means that the range goes past 10% either way.

| | macOS 15 | macOS 26 |
|---|---|---|
| Read a large window again ², median | 0.964 (0.908–1.041) | 1.026 (0.914–1.117), open |
| The same ², slowest 5% | 0.995 (0.869–1.056) | 0.986 (0.919–1.257), open |
| The same, first run, median | 0.961 (0.906–1.094) | 0.948 (0.854–1.087), 10 rounds |
| First read of an app just started, median | 1.101 (0.917–1.210), open | 1.062 (0.948–1.319), open |
| The same, slowest 5% | 0.754 (0.684–1.117), open, 9 rounds | **1.319 (1.043–1.319), 6 rounds** |
| Set two fields and read them back ², median | 0.977 (0.894–1.047) | 1.008 (0.972–1.046) |
| Choose from a menu | 1.000 (0.994–1.015) | 0.996 (0.988–1.005) |
| Press a button | 0.999 (0.995–1.009) | 1.005 (0.993–1.012) |
| The reader's own processor time | 0.564 | 0.577 |

Nearly all of a read is the app answering, so the language hardly shows. Every contact read was right in the app's own record: 162 of 162 and 154 of 154.

**Reads are slow in both.** The large window took 0.6 s on macOS 15 and 1.5 s on macOS 26 (median ²). That is the test app and the system, and no choice of language mends it. The hands have to ask for less.

## Events

Rust and Swift heard exactly the same number in every AppKit and SwiftUI test, and none was lost while reading all the time.

| Time from the change to the event, median | |
|---|---|
| AppKit | 0.4–2.7 ms |
| SwiftUI | mostly 25–45 ms; fields, progress and sliders 3–11 ms |
| Chrome ² | mostly 2–11 ms; progress up to 16 ms, status text 25–28 ms; the slowest took about 105 ms |
| `AXMenuClosed` | comes **before** the menu is gone from the screen: 6.8 ms (3.9–15.5) on macOS 15, 12.2 ms (5.0–25.6) on 26 |

- `AXMenuOpened` and `AXMenuClosed` came for every choice. `AXMenuItemSelected` never came.
- **After `AXMenuClosed`, look whether the menu is gone.** The event alone is too early.
- Listen on the app, not on each element. It hears as much or more, but for status text and busy marks in Chrome only the app hears anything.

**Some changes send no event of their own**, so silence never means that nothing changed:

- AppKit: views added, removed, shown or hidden; on macOS 26 also a button's title and whether it is enabled.
- SwiftUI: a selected row, text out of view, mostly whether a button is enabled; on macOS 26 also a pop-up's choice.
- Chrome ²: ordinary text on a page, 500 quick changes of it, elements added, removed, shown or hidden, a slider, whether a button is enabled. An alert was heard in 4 and 5 of 10 tries.
- SwiftUI joins quick changes: of 500 it sent 406 (macOS 15) and 478 (macOS 26). AppKit sent all.

## Open

- **The slowest first reads on macOS 26.** Six rounds are too few to judge. HAND-3.1 measures it again with its real reader.
- **Memory.** Over about 100 reads the heap went from 197 to 208 KB in Rust and from 231 to 227 KB in Swift, with no leaks in either. Too short to judge. HAND-3.1 has a long run of reads with a flat heap as its own check.
- **The test app grew** by 584 KB (macOS 15) and 817 KB (macOS 26) with each read, whoever read it, and slowed down. Why isn't known. The second run used each copy for a few reads only. Whether real apps do this isn't known either.
