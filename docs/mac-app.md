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
| 15.8.3 and 26.7.3 (ARM) | runs, without the permission, and gets the key | not tried |

It also depends on where it is. Tried on macOS 15.8.3 and 26.7.3, each time cut loose, with a small program in its place (run 52125227490):

| Where `app-store` is | thirdhand has no permission | thirdhand has it |
|---|---|---|
| beside `thirdhand`, in `Contents/MacOS` | without it | **has it too**, so it ends before the key |
| `Contents/Helpers/app-store` | without it | without it |
| `Contents/Helpers/app-store.app`, an app of its own | without it | without it |
| outside the app | without it | without it |

So macOS takes a program in an app's own folder of programs for that app. `app-store` is an app of its own inside thirdhand.app: `Contents/Helpers/app-store.app/Contents/MacOS/app-store`. It then also has a name of its own in macOS's questions.

The test is `crates/mac-app/tests/loose.rs`. It says which of the two it could see, since that depends on who starts it.

**What this costs.** macOS then also asks about `app-store` by itself, and no longer goes by what PurePoint was allowed, when it reads a project in Documents, on the Desktop or in Downloads. Not tried yet.

## Who is vouched for

PurePoint's app introduces its daemon by contract C14. How the two signatures are checked is in [questions.md](questions.md), part 5, and in `crates/mac-app/src/signature.rs`. "Our team" is the one that signed thirdhand itself. A copy signed for nobody has none, so nobody can be introduced to it.

Why nobody is vouched for is told to PurePoint's daemon when a question comes up in thirdhand's own window ([questions.md](questions.md), part 1), and is in the log.

The version of PurePoint's app since which it is trusted with this is written into `app/mac/src/callers.rs`. None is yet.

## Stop, with two copies

Each copy has a note of its own in `~/.thirdhand`: `stopped` for the stable one, `dev.purepoint.thirdhand.test.stopped` for the test one. Stop writes both, and a running copy hears of it when the folder changes. A yes to go on removes only the note of the copy that asked. A note that is gone never makes a running copy go on, since any program can remove a file.

## Starting, updating and going back

Tried on macOS 15.8.3 and 26.7.3 (ARM), first with a small app in thirdhand's shape (runs 52120092898 and 52125227490), then with thirdhand.app itself in two versions. The certificate was made on the machine. `app/mac/tests/try.sh` does the second part again before each release.

| Question | Answer |
|---|---|
| Does `SMAppService` take the launch agent of an app that was signed for nobody? | Yes, in 0.1 s at most and without asking the person |
| Does the first message start it? | Yes, answered after 0.1 to 0.2 s |
| Does a running thirdhand notice when the permission is given or taken away? | Yes, once macOS announces it. The announcement was made by the trial, not by the switch in System Settings |
| Does the permission hold over an update, and back? | Yes, if both were signed with the same certificate |
| And for another's app with our identifier? | No. Ours has it again once it is back |
| Signed for nobody, a new build? | It has to be given the permission again |
| What does an agent notice that stays connected through an update? | Nothing: the next call goes to the new version. An update takes 0.3 to 0.4 s |
| A new version that never answers? | It went back by itself after 27 to 30 s, and the next answer said so |
| An update that is killed? | 13 moments on each system: one whole version was there each time, the old or the new one, and answered within 0.2 s |
| Can a program that launchd started borrow the front? | Yes, 51 ms at most each way |
| A test copy beside the stable one? | Each has its own agent and its own permission |

**A new version that doesn't start** is given up on, also if it takes the connection and never answers: 5 s for an answer, 10 s to start, and 30 s for everything that one version has the other do. The one before comes back, and the next agent hears one fixed sentence about it. The reason is only on the screen of whoever updated.

**A running version that hangs** can be updated, quit and stopped all the same: launchd ends it, after 7 s by force. An update takes one for hanging that says nothing for 40 s, since it waits up to 20 s for a moment without calls.

**`thirdhand stop` needs neither the socket nor a turn.** It writes the notes of all copies first, and each as a new file, so that a running copy looks. Then it asks the process that stays. If that can't be reached but holds the lock beside its socket, or doesn't answer, it is ended.

**No links.** An app that is a link, has one in it, or shares a file with another place isn't taken, and nothing registers or is exchanged but in `/Applications` itself. So whoever may not write there, on most Macs anyone who isn't an administrator, can't install or update it by themselves. Links and the place are looked at again right after the exchange, before anything of the new version runs. Otherwise what is behind a signed app could be somebody else's to exchange.

**After a kill in between** there is one whole version, but it can be a new one that doesn't start. The one before is kept right after the exchange, so `thirdhand back` leads to it. In the moment between the two it isn't kept yet; `thirdhand back` then says that there is none, or leads to the one before that.

**The Mac switched off** in the middle of an update can't be shown on hosted machines. The new version is put on the disk for good before the exchange.

**launchd lets 10 s pass between two starts** of an agent unless its file says otherwise. An update right after `thirdhand quit` failed because of that, so the file now says 1 s, and an update waits its turn for up to 10 s.

## macOS's permission, from 27.3 on

The person allows single apps there, or all of them, and macOS shows no window about it by itself. None of this was seen on a real 27.3: no hosted Mac has it. The logic is in `app/mac/src/allows.rs`, and its tests have a macOS and a clock that are made up.

- **Asked for when it is needed.** An agent's first step in an app that isn't allowed brings up a window of ours: which app, and what to do in System Settings. The rules come first, so no agent brings it up for an app it may not use anyway. Nothing has been done with the app by then.
- **The call waits** for up to 45 s from when the window is up, as long as the person has touched the Mac in the last minute. Our windows come one at a time, so before that it can wait as long for its turn. A stop ends the wait at once, and so does an agent that goes. No other app, no front and no input is held meanwhile. Once the permission is there, the app and the rules are looked at again, and the call goes on.
- **If it isn't given**, the agent hears that the permission is missing, whether the person was just shown where to give it, and that nothing was done. A window that never had its turn was shown to nobody: the agent hears that and can try again, and the 10 minutes don't count.
- **The window comes at most every 10 minutes** for the same permission, for all agents and copies together, also after a new start. Whether it is allowed is looked at each time all the same. What says so are files in `~/.thirdhand/asked`. Any program can change them: then the window comes once more, or an agent is only told.
- **Opening Third Hand in Applications** always shows it if something is missing. Else a short sentence says that nothing is, or that the person has stopped it. On an older macOS its own window comes if nothing is allowed yet. Several openings at once are one.
- **That window has the button "Stop agents"**, which does what the stop key does, so no agent may keep it away. A question that is up when they open Third Hand comes forward, and the window comes after it. If a question comes while it is up, it makes room once, at once, and comes back. From then on it stays for at least 15 s each time, however many more wait, and never goes while the person's focus is in it. In all it lasts 5 minutes, but while the stop key is gone it comes back until they press OK. Only the first time does it make a sound. A question that waits behind it meanwhile can run out. Then nothing is done, and the agent hears that the person was never shown it and that it can ask again.
- **While agents are stopped the button is "Let agents go on"**, without another question, since no program can press it. But any program can open Third Hand, so the window says to press OK if it wasn't them. After that OK, or "Not Now", an opening shows nothing for a minute unless the Mac was touched since: then a program opened it, and not a person.
- If they are stopped or go on while the window is up, it comes again with what holds then.
- **No other start shows anything**: not by an agent, a command, launchd or an update.
- `thirdhand status` says what macOS allows, and where the app is.

Not known: whether the button leads to the right page of System Settings on 27.3. It names the page by the address it had before.

Our windows come one at a time. An agent's window about a permission makes no room, and with two of them ahead, up to 45 s each, the minute of an agent's question can run out before anyone saw it. Then nothing is done either, and the agent hears the same.

If a process of thirdhand runs already, macOS can tell that one that the app was opened (`crates/mac-app/src/reopened.rs`). Else it starts the program without a word, which has the other started. Both leave the same file in `~/.thirdhand`. A program could write it too, and gets no more by that than by opening the app.

## A stop key that another program took

Another program can take Control-Option-Escape for itself alone at any time, and macOS says nothing (`docs/mac.md`). So whether it works is looked at while no agent is at work: as a call begins, for `thirdhand status`, and when Third Hand is opened, at most every 10 s. If it is lost, one sentence says so, with the other way to stop: "Control-Option-Escape doesn't work now, because another app has it. Open Third Hand to stop agents." There the button "Stop agents" works with or without the key. The sentence stands in `status`, and at the head of the next answer to each agent, once until the key is back. The opened window ends it with "Press Stop agents below." and says it in the heading too, unless a permission is missing. If the other program gives the key back while the window is open, the window goes on saying so until they close it, 5 minutes at most: looking more often could lose a press. If it isn't known whether the key works, it says "may not work now", and names no other app.

## What it can't keep out

- **An older release that somebody has.** The question for going back names both versions, and `back` exchanges only for the one that was agreed to. That guards against an accident, not against a program that brings an older release along: it is signed by us too. It can be put where the version before is kept, or be opened by itself. By its signature macOS's permission should hold for it as well; that wasn't tried. Remembering the lowest version somewhere safe would help only against releases that already look there.
- **A program that takes the socket's name** while thirdhand isn't running, and plays thirdhand to an agent. It can tell the agent anything, and use no app by it: the permission isn't its own. The token of the other end would allow a check.
- **A program that removes the socket and the lock beside it.** Then a thirdhand that runs counts as gone: `thirdhand quit` says that it wasn't running. `thirdhand stop` still reaches it, by the note.
- **A program that ends thirdhand.** Every program of the same person can. A stop is noted for the next start, and any program can take the note away while thirdhand isn't running.

## A signed build counts for good

Whatever was signed as a release once passes as its version for ever, also a candidate that was only for a trial: somebody may have a copy. So:

1. **A version is only ever one commit.** Its candidates and the release are signed each for itself, but from the same commit; `version.sh` refuses a tag on another one. If a candidate had a fault, the mended one gets a higher number, and the faulty number is never released. `thirdhand update` takes only a higher number, so whoever has a candidate gets the release of the same number by removing the app and installing it.
2. **A run that only proves the signing uses 0.0.1.** Nothing takes that for an update.
3. **`SINCE` is set last**, to the version of exactly the published PurePoint that passed `introduction.yml`, on macOS 26, and on 27 where a hosted Mac has it. PurePoint's app needs 26.1; on an older macOS thirdhand asks in its own window. Its candidate goes through the same before, only to find faults early: PurePoint builds a release anew. The signed candidate that names it comes after that. If a PurePoint lets a wrong daemon be vouched for, the mended one gets a new number, and `SINCE` names that. A signed thirdhand never names one that hasn't passed, since that copy would vouch for it for good. Trials before that use a build that nobody signed, on hosted machines.
4. **A release for Windows is never marked "latest" on GitHub.** The command people install with, `install.sh` itself and `thirdhand update` all fetch from the latest release, and would find nothing for the Mac there. Before the first release for Windows, `install.sh` and `thirdhand update` have to look for the newest release that has the Mac's zip. The rule still holds after that, since every copy that is out by then goes on asking for the latest.

What goes by the version of thirdhand:

- **`thirdhand update <file>`** takes every app with our signature, checked by Apple, and a higher version, and asks nobody. So a faulty candidate is an update for whoever has an older version, until they have a newer one.
- **`install.sh`** looks at the signature and not at the version. It only fetches the newest release.
- **PurePoint** wants 0.3.0 at least, by what thirdhand says of itself over the socket. That tells whether the two fit together. It proves nothing: any program that has the socket's name can say it (see above).

## Still to try, with the real signature

- Updating from an ordinary Terminal and from an agent's app. macOS protects a team's apps from other programs, and the certificate on the hosted machines has no team, so `try.sh` can't show whether that stands in the way.
- That an agent which stayed connected through an update starts the new version when launchd had forgotten it. By reading: the program that is in the app now is the one that registers, not the agent's own.
