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
| 26.7.3 (ARM), beside `thirdhand` in the app's folder of programs | ends before the key: it still had the permission | not tried |
| 26, in an app of its own, and 15 | not tried yet | not tried yet |

So `app-store` is an app of its own inside thirdhand.app, `Contents/Helpers/app-store.app`, with an identifier of its own. In thirdhand's folder of programs it kept thirdhand's permission, although macOS counted it for itself (run 52120092898). Why isn't known yet: the next trial has it in four places, with and without thirdhand's permission.

The test is `crates/mac-app/tests/loose.rs`. It says which of the two it could see, since that depends on who starts it.

**What this costs.** macOS then also asks about `app-store` by itself, and no longer goes by what PurePoint was allowed, when it reads a project in Documents, on the Desktop or in Downloads. Not tried yet.

## Who is vouched for

PurePoint's app introduces its daemon by contract C14. How the two signatures are checked is in [questions.md](questions.md), part 5, and in `crates/mac-app/src/signature.rs`. "Our team" is the one that signed thirdhand itself. A copy signed for nobody has none, so nobody can be introduced to it.

The version of PurePoint's app since which it is trusted with this is written into `app/mac/src/callers.rs`. None is yet.

## Stop, with two copies

Each copy has a note of its own in `~/.thirdhand`: `stopped` for the stable one, `dev.purepoint.thirdhand.test.stopped` for the test one. Stop writes both, and a running copy hears of it when the folder changes. A yes to go on removes only the note of the copy that asked. A note that is gone never makes a running copy go on, since any program can remove a file.

## Starting, updating and going back

Tried on macOS 26.7.3 (ARM) with a small app in thirdhand's shape, run 52120092898. The certificate was made on the machine.

| Question | Answer |
|---|---|
| Does `SMAppService` take the launch agent of an app that was signed for nobody? | Yes, in under 0.1 s and without asking the person |
| Does the first message start it? | Yes, answered after 0.1 to 0.2 s |
| Does the permission hold over an update, and back? | Yes, if both were signed with the same certificate |
| And for another's app with our identifier? | No. Ours has it again once it is back |
| Signed for nobody, a new build? | It has to be given the permission again |
| Exchanged without registering again? | The old one runs on, and the new one is there after its end, but took 6 s to start |
| Can a program that launchd started borrow the front? | Yes, 3 to 38 ms each way |
| A test copy beside the stable one? | Each has its own agent and its own permission |
