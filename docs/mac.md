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
