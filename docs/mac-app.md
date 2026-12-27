# thirdhand.app on the Mac

What the app rests on, each with where it was tried. What isn't tried yet says so.

## `app-store` never has the permission to use other apps

PurePoint gives `app-store` a key that reaches every app of a team. So it mustn't also be a way to the person's screen. macOS counts a program under the one that is answerable for it, which is often the app that started it: started by one that has the Accessibility permission, `app-store` would have it too.

The order in `app/mac/src/store.rs`, before anything else:

1. **It cuts itself loose.** If macOS doesn't count it for itself, it starts itself again in the same process, with `responsibility_spawnattrs_setdisclaim`. What is open stays open, the pipe with the key too.
2. **It asks macOS whether it has the permission** (`AXIsProcessTrusted`), and ends if so.
3. Only then does the tool begin, and only that reads the key.

Apple documents neither `responsibility_spawnattrs_setdisclaim` nor `responsibility_get_pid_responsible_for_pid`, which step 1 also uses. [Qt](https://www.qt.io/blog/the-curious-case-of-the-responsible-process) and LLDB use the first. If one of them goes away or does nothing, step 2 still holds: `app-store` then doesn't run at all when it is started by a program with the permission.

| macOS | Started by a program with the permission | The first step left out |
|---|---|---|
| 27.2.1 (ARM) | runs, without the permission, and gets the key | ends before the key |
| 26 and 15 | not tried yet | not tried yet |

The test is `crates/mac-app/tests/loose.rs`. It says which of the two it could see, since that depends on who starts it.

**What this costs.** macOS then also asks about `app-store` by itself, and no longer goes by what PurePoint was allowed, when it reads a project in Documents, on the Desktop or in Downloads. Not tried yet.

## Who is vouched for

PurePoint's app introduces its daemon by contract C14. How the two signatures are checked is in [questions.md](questions.md), part 5, and in `crates/mac-app/src/signature.rs`. "Our team" is the one that signed thirdhand itself. A copy signed for nobody has none, so nobody can be introduced to it.

The version of PurePoint's app since which it is trusted with this is written into `app/mac/src/callers.rs`. None is yet.

## Stop, with two copies

Each copy has a note of its own in `~/.thirdhand`: `stopped` for the stable one, `dev.purepoint.thirdhand.test.stopped` for the test one. Stop writes both, and a running copy hears of it when the folder changes. A yes to go on removes only the note of the copy that asked. A note that is gone never makes a running copy go on, since any program can remove a file.
