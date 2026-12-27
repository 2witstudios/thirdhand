# What the Mac hands have to handle

Each with where it was seen. A guess says so.

## A question from macOS is open

Seen on hosted macOS 26.7.3 (run 52047027691): "Allow Python to find devices on local networks?" came up by itself, and nobody answered.

- `UserNotificationCenter` was the front process, though the menu bar showed another app.
- Setting `AXFrontmost` had no effect: 24 of 24 steps that needed the front failed. Steps from behind went on as usual.

What the hands will do:

1. On `Front`, look first whether such a question is open. If so, answer at once with `Cannot`, in our own words: "macOS is asking the person something, and nothing can come forward until they answer. Tell them." The engine puts those words in the receipt as they are.
2. Take it as open only if the process in front is one that asks for macOS **and** it has a window on screen [to test].
3. Never read or answer it. Programs that ask for macOS are `OffLimits`, because an answer there can give an agent rights the person didn't.

Which programs ask: `UserNotificationCenter` [seen]. `CoreServicesUIAgent` for an app that was downloaded, `SecurityAgent` for a password [guesses, to test].

## Who is in front

Measured on hosted macOS 15 and 26 (runs 52052570293 and 52053460920, branch `pu/mac-front-spike`).

- **The record** follows `didActivateApplicationNotification`. It came 3 to 5 ms (median) after the request, 15 ms at most, and none was missed. Hiding, quitting and killing the app in front are reported too. On a quit or kill, `didDeactivate…` names no process (-1) and comes after the new app's notice, so the record never uses it.
- **It needs a main run loop that turns.** With the main thread busy for 1 s, the notice came 1 s late and `frontmostApplication` was wrong all that time. Nothing slow runs on the main thread.
- **Ask macOS to bring an app forward, never the app.** `NSRunningApplication.activate` took 2 to 20 ms even for an app that hung (20 of 20), and the front could be given back at once and stayed there (10 of 10). `AXFrontmost` waits for the app, gives up, and the app still comes forward when it wakes, even if another app was asked again meanwhile (10 of 10).
- **Judge by the record, not by the answer.** `AXFrontmost` on a hidden app answered 0 and did nothing.
- **The app in front isn't always the one that gets the keys.** Spotlight, or a panel that doesn't activate its app, isn't in the record. The system-wide `AXFocusedApplication` names it, in under 1 ms mostly (10 ms at most seen). It has no event, so it is asked just before keys are sent. An error means "not known", and then nothing is typed. For about 0.1 s after a hanging app gave up the front, it wasn't right yet.

Open: whether `activate` is refused while a person works in another app, and whether it brings back a hidden app [to test].
