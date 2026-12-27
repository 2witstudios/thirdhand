# Questions to the person

Before a risky step the person is asked. This page says where, what counts as their yes, and how thirdhand can know that an answer is theirs.

## 1. Where the question goes

| Who calls | Where | How long |
|---|---|---|
| A client that is vouched for ([`Who`](../crates/server/src/host.rs) says `speaks_for_person`), and names the extension `dev.purepoint/person-only` | in the chat of the agent that called, by way of PurePoint | 10 minutes, and half a minute for its word to arrive |
| Everyone else | in thirdhand's own window | 1 minute |

Any program can name the extension. That alone changes nothing.

The words in a chat are PurePoint's contract, [`person-only-questions.md`](https://github.com/2witstudios/PurePoint/blob/main/docs/reference/person-only-questions.md), matched letter by letter. A chat takes one line of at most 300 characters. A question that is longer goes to the window whole; it is never cut to fit. The window shows the first 1000 characters of a step's name, and says how many more there are.

## 2. What is a yes

Only `accept`, with `"allow": "once"` in its content and `"dev.purepoint/answered-by": "person"` in its `_meta`. PurePoint takes `_meta` out of whatever an agent sends.

| What came back | The agent hears |
|---|---|
| their yes | the step's receipt |
| `decline` with the person's name on it | The person was asked and didn't allow it. |
| `timeout`, `withdrawn`, or nothing in time | The person was asked and didn't answer, which counts as a no. |
| `nobody`, or anything else, a yes without the person's name included | The person couldn't be asked, which counts as a no. |

Each no ends with: Don't look for another way.

"job" isn't offered yet. It comes with approved jobs.

PurePoint shows the same question only once after a no or after no answer: asked again, it gives the same answer at once, until the person writes something in that chat. So an agent that tries again hears of the no without the person having been asked a second time.

## 3. What a yes is for

- **One question.** Each has a `requestState` of its own that can't be guessed. It works once, and only for the same call with the same arguments. An answer to one question is no answer to the next.
- **What was asked.** After the answer the window is read again and the step is judged again. Everything the step was judged by has to be what it was: the control, the kind of risk, and in its window every word, field, tick, choice and selection. Only a clock may go on, if it is no part of what is asked. Otherwise nothing is done, and the agent is told that the yes was for something else.

## 4. While the person thinks

- The agent keeps its place in that app. Another agent waits a minute and is then told that a question to the person is open. Other apps are free.
- No list of options is left open: it would have the person's keyboard. It is closed before they are asked and opened again after a yes.
- A stop or a cancelled call ends the wait at once. The card in the chat stays until PurePoint takes it away, because this version of MCP has no way to take a question back. An answer to it does nothing.

## 5. Knowing that the client is PurePoint

Not built. It comes with `app/mac` (HAND-3.1), behind `Who`. Until then nobody is vouched for, nothing is let through in between, and every question goes to thirdhand's window. What follows is the plan. What is marked [tested] was tried on a hosted Mac with macOS 26.7.3 and PurePoint 0.21.0, as it is delivered ([run 52047872295](https://github.com/2witstudios/thirdhand/actions/runs/52047872295), branch `pu/mac-gate`).

**PurePoint's daemon connects to thirdhand's socket itself** for questions that go to a chat. The first line of [`link`](../crates/server/src/link.rs) allows that already. The relay, `thirdhand mcp`, stays for everyone else. Its signature is thirdhand's own, whoever started it, so nothing that comes through it is vouched for.

**The app introduces its daemon.** The daemon is a program of its own, `pu-engine`, and agents can run it too, with a home of their own. A signature on it says which program it is, not who started it. `launchd` doesn't start it either: PurePoint.app does, as its child. So:

1. PurePoint.app connects to thirdhand. thirdhand checks it by its audit token and the app's own requirement, as below.
2. The app gives thirdhand the audit token of its daemon.
3. thirdhand vouches for that token only, until that process ends. A `pu-engine` that an agent started is never introduced.

### Checking the app

**Never by process ID.** The system gives numbers out again. Between looking one up and checking its signature, the program behind it can end or turn into another. `Peer::process` is for showing, not for trust.

**By audit token.** The kernel makes one for each process. It holds the process ID and a version that changes whenever the number is given out again or the process runs another program, so a token never comes to mean something else.

1. The app connects by XPC, not by the socket. There the kernel puts the sender's token on every message, and `xpc_connection_set_peer_code_signing_requirement` has the system check it. The socket won't do: `getsockopt(SOL_LOCAL, LOCAL_PEERTOKEN)` looks the process up when asked, and doesn't keep who connected [tested: once the client ran another program, the token was that program's]. An agent's program could connect, leave the socket to a child, and then turn into the real app.
2. `SecCodeCopyGuestWithAttributes` with `kSecGuestAttributeAudit` gives the running code of that token.
3. `SecCodeCheckValidity` against a designated requirement written into thirdhand: Apple's chain, a Developer ID certificate, PurePoint's team, and the identifier of the app, not the daemon's.

       anchor apple generic
         and certificate 1[field.1.2.840.113635.100.6.2.6] exists
         and certificate leaf[field.1.2.840.113635.100.6.1.13] exists
         and certificate leaf[subject.OU] = "<team ID>"
         and identifier "com.2witstudios.PurePoint"

4. Refuse it if it isn't running with the hardened runtime, or has `get-task-allow`, `disable-library-validation` or `allow-dyld-environment-variables`: another program could then put its own code inside.
5. Anything that fails means not vouched for. The question goes to the window.

### Can an agent get the real app to introduce a daemon of its choice?

Yes, if the app introduces whatever daemon it uses. All three ways that its code suggested work [tested]:

- **Its environment.** A copy of the app started with another `HOME` started the real `pu-engine` as its child, and that served a socket under the agent's `HOME`. Every signature was right. Such a daemon keeps its state where the agent says, and doesn't know that agent as one of its own.
- **A daemon that was there first.** The agent started the real `pu-engine` before the app. The app used it and started none itself. The signature was right; only the parent was wrong.
- **A replaced helper.** From a copy of the app with `pu-engine` taken out or exchanged, the app ran the agent's program as its child. The running app still passed `SecCodeCheckValidity`; only the check of the app on disk failed (-67054 and -67021). The agent's program itself failed PurePoint's requirement (-67050).

So no single check is enough. An introduction counts only if all of these hold:

1. The app started the process itself, from its own bundle. This closes the second way.
2. It started it with an environment it made itself, and with the home from the user's account, not from `HOME`. This closes the first.
3. thirdhand checks the introduced process by its token, against PurePoint's team and the identifier `pu-engine`, and checks the app on disk too (`SecStaticCodeCheckValidity`). This closes the third.

The first two are PurePoint's to build, and thirdhand can't check the second from outside. So it takes introductions only from a version of the app that has both. None of this has been tried yet: when it is built, the three ways are tried again and each must be refused.

One thing no introduction closes. PurePoint counts a process it can't trace to an agent as the person, for example one started through `launchctl` or `ssh localhost`, and its contract says so. An agent with a full shell can answer the real daemon that way.

## 6. thirdhand's own window on Windows, and what it can't keep out

The window takes a click only from the person's own mouse, pen or finger, and a key only from a real keyboard, once the person has come to the window with it (below). A click or key that another program made, a message sent to the window, and UI Automation all answer nothing. A key the person was already typing doesn't either. On hosted machines each of these ways is tried against it, and first against an ordinary form, where it has to press a button.

**The limit: a program with the person's own rights.** Windows keeps apart what belongs to different people, not what one person runs. The ways above don't answer the question, and the window doesn't take a click while something lies over it. But such a program can go around it:

- write into thirdhand's memory, or load code of its own into it
- end thirdhand, or start a changed copy of it
- show a window that looks like thirdhand's, so that the person presses something they don't understand
- do the thing itself: work the other app directly, without thirdhand

So the question holds back an agent that uses thirdhand's tools, and stray clicks and keys. It doesn't hold back a hostile program that already runs as the person. No window of ours could, and running thirdhand with more rights than the person has would only make it a better target.

**Not tested yet:**

- **A real click on Allow.** Hosted machines have no real mouse. It is on the owner's list of checks by hand.
- **Remote Desktop.** Whether a click made at the other end counts as the person's isn't known. If it doesn't count, nobody can say yes that way until there is another way to answer.
- **A real keyboard, and a screen reader's voice.** Hosted machines have neither. Both are on the owner's list of checks by hand: every answer by keys, once with Narrator and once with NVDA.

### Without a mouse

1. When a question appears, screen readers are told, with the keys that lead to it: **Ctrl+Shift+F11**. The focus stays where the person is typing.
2. Those keys bring the focus to the window and answer nothing. It starts on "Don't allow".
3. Tab and the arrow keys move between the answers, and Space presses. Escape and Return are a no, wherever the focus is.
4. After the answer the focus goes back where it was.

`thirdhand question-keys ctrl+shift+f9` chooses other keys. They belong to thirdhand only while a question stands. If another app has them, the first of Ctrl+Shift+F11, F10 and F9 that is free is used, and the window says which. Ctrl and Alt together aren't possible, because on many keyboards they write letters. The [Windows key and F12](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-registerhotkey) are kept for the system and for debuggers. None of the three is in the lists of [Windows](https://support.microsoft.com/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec), [Narrator](https://support.microsoft.com/windows/appendix-b-narrator-keyboard-commands-and-touch-gestures-8bdab3f4-b3e9-4554-7f28-8b15bd37410a), [NVDA](https://download.nvaccess.org/documentation/userGuide.html) or [JAWS](https://support.freedomscientific.com/Content/Documents/Manuals/JAWS/Keystrokes.pdf).

**Any program can press those keys too,** while the person is typing. So keys count only after the last of them has been let go in this window by a real keyboard, and 0.7 seconds after the focus came. If that doesn't happen, the focus goes back after one and a half seconds. What the person types in that time answers nothing, and is lost to their app.

**Pressing a button through UI Automation answers nothing.** It doesn't say which program asks. The window then says that Space is needed.

**Narrator is told by a [notification](https://learn.microsoft.com/windows/win32/api/uiautomationcoreapi/nf-uiautomationcoreapi-uiaraisenotificationevent).** NVDA [leaves those out](https://github.com/nvaccess/nvda/blob/master/source/NVDAObjects/UIA/__init__.py) when they come from an app that isn't in front, so the window also raises a system alert, which it reads.

**Programs with UIAccess count as a real keyboard.** Windows [reports their input as coming from hardware](https://learn.microsoft.com/windows/win32/api/winuser/ne-winuser-input_message_origin_id), so thirdhand can't tell it from real keys. Windows' own on-screen keyboard and Narrator ask for that right in their manifests. It is accepted, because people who need such a program should be able to answer. By default a program gets it only if it is [signed with a certificate the computer trusts, and lies in a folder that only administrators can write to](https://learn.microsoft.com/windows/security/application-security/application-control/user-account-control/settings-and-configuration).
