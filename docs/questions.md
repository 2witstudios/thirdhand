# Questions to the person

Before a risky step the person is asked. This page says where, what counts as their yes, and how thirdhand can know that an answer is theirs.

## 1. Where the question goes

| Who calls | Where | How long |
|---|---|---|
| A client that is vouched for ([`Who`](../crates/server/src/host.rs) says `speaks_for_person`), and names the extension `dev.purepoint/person-only` | in the chat of the agent that called, by way of PurePoint | 10 minutes, and half a minute for its word to arrive |
| Everyone else | in thirdhand's own window | 1 minute, and longer while the person is at it |

In the window the minute doesn't run out while the person's focus is in it, since whoever answers with keys or has it read out needs longer. A minute after the focus has gone, or five minutes after the question came, it ends without an answer. A window that can't say where the focus is ends after the minute. Windows come up one at a time, and the time of one that waits for another runs all the same: it can be over before anyone has seen it, or soon after. Then nothing is done, and the agent hears that nobody answered.

Any program can name the extension. That alone changes nothing but what the next paragraph says.

**The client hears at once that a question is in the window**, since the person may be somewhere else, with their phone. It is news of the request that waits, sent as the window is asked for:

```json
{"jsonrpc": "2.0", "method": "notifications/progress", "params": {
  "progressToken": "…", "progress": 1,
  "message": "thirdhand asks in its own window on this computer, for 60 seconds: PurePoint's app hasn't introduced its daemon yet",
  "_meta": {"dev.purepoint/asked-in-window": {"why": "PurePoint's app hasn't introduced its daemon yet", "seconds": 60}}}}
```

- Only a client gets it that names the extension and gave the request a `progressToken`. `progress` counts the windows of one request.
- **`why` is why it isn't in the chat.** For a client that is vouched for: the question is too long for a chat. For PurePoint's daemon, known by its signature whoever started it: no version of the app is trusted yet, the app hasn't introduced its daemon yet, it introduced another one, or the introduction was refused, because the app is too old or by which check. **Everyone else hears only** that thirdhand can't tell that this program speaks for you. A copy of thirdhand that no team signed says so of itself, to all.
- It says nothing of the question, the window or the page. Whoever isn't vouched for would learn there what they may not read.
- Only an introduction that PurePoint's app sent itself changes the reason. Any program can send one, and would choose what the person reads.
- `seconds` counts from then on, also while another question is up. It takes longer while the person's focus is in the window.
- Nothing says that the window has closed: the call goes on or ends. And nothing is told of macOS's permission for one app, which the person gives on the Mac itself. The agent's answer says that.

A client that is vouched for says which rules hold for its agent (`dev.purepoint/caller`), with **every request to use a tool, also the one that brings an answer**, and hears which of them counted and how often (`dev.purepoint/used`). This computer's own rules are one more layer. If that is missing, or anything in it can't be read, nothing is done: a rule that was left out could have been a "never". An answer that comes this way, or from a client that isn't vouched for any more, doesn't count, and the call that waited for it ends as if the person couldn't be asked. **The newest rules hold**: from the answer on, every step that isn't done yet is judged by the rules that came with it, the one that was asked about included. So a "never" that the person sets while a question is open counts at once, and a yes doesn't pass it. What they allowed in this call stays allowed, and a rule that counts once has counted. **Of a client that isn't vouched for the rules count only where they are stricter.** They are layers beside this computer's own, and of the layers the strictest counts, so they can take away and never give. What it says was allowed for good (`kept`), and which agent and job it is, counts for nothing: any program can write itself some. It too hears which of its rules counted, and nothing is done if they can't be read. A message with the same key twice in one object is refused, whoever sent it: only the last would be read, and the other could be the rule that says no. [The contract](contract.md) §6 has the rules.

The words in a chat are PurePoint's contract, [`person-only-questions.md`](https://github.com/2witstudios/PurePoint/blob/main/docs/reference/person-only-questions.md), matched letter by letter. A chat takes one line of at most 300 characters. A question that is longer goes to the window whole; it is never cut to fit. The window shows the first 1000 characters of a step's name, and says how many more there are.

## 2. What is a yes

Only `accept`, with a word in its content that the question offered, such as `"allow": "once"`, and `"dev.purepoint/answered-by": "person"` in its `_meta`. PurePoint takes `_meta` out of whatever an agent sends.

| What came back | The agent hears |
|---|---|
| their yes | the step's receipt |
| `decline` with the person's name on it | The person was asked and didn't allow it. |
| `timeout`, or nothing in time | The person was asked and didn't answer in time. |
| `withdrawn` | The question was withdrawn before the person answered it. |
| `plan` | The person's chat can't show a whole plan, so they weren't asked. |
| `invalid` | The person wasn't asked, because this tool made a mistake in the question. |
| `limit` | The person wasn't asked, because this call had asked too many questions already. |
| `nobody`, a word that isn't known, or anything else, a yes without the person's name included | The person couldn't be asked. |

Only the second says that the person didn't allow it. After each of the others comes: Without their yes this isn't done. And after everything that is no yes: Don't look for another way.

Besides `once` a question can offer:

- **`job`**, if one rule can say it and it is known which job this is. thirdhand keeps that until the job ends.
- **`always`**, together with the rule that it makes. thirdhand keeps nothing: whoever showed the question keeps the rule and sends it with the next call. "Never" comes back as `decline`, and is kept there too. For a rule about an app or a website alone the message is there and empty (`""`), and the chat puts the question in its own words.
- **The rule without `always`**, where only "never" can be kept: for a website with a port (`example.com:80`), and where the question left something out or doesn't say what the step is done to, for everything that costs money, and where the text for the button is too long. The message then says why, if it still fits: “No “Always”: it is about money.” Such a rule has no `exactly`.

In thirdhand's own window nobody keeps an "always" or a "never". The third button there is **"Allow until it closes"**. It holds until the program that asked disconnects, and **12 hours from that yes** at the latest, since some programs stay connected for weeks. Another connection begins with nothing, also from the same program. The 12 hours are measured twice: by the clock on the wall, and by one that nobody can set and that goes on while the computer sleeps. Whichever says 12 hours first ends the yes. If the two disagree by more than a minute on how long ago it was, somebody set the clock, forward or back, and the yes has ended: nobody could say any more how long ago it was given. On a platform without the second clock the button isn't offered.

The question says whether it can be had (`Question::for_job`), and `server::longer` has the words for the button and the window. It is there for a new app, a new website or one button that isn't known, and the window then says "at most 12 hours".

A yes for a job is looked up before each step and not once for the whole call. So a step asks anew if the yes ended while the steps before it were done.

The person's stop ends every yes of this kind, wherever it was said, and every call that is running, also if they let agents go on right after. What such a call had left isn't done.

PurePoint shows the same question only once after a no or after no answer: asked again, it gives the same answer at once, until the person writes something in that chat. So an agent that tries again hears of the no without the person having been asked a second time.

## 3. What a yes is for

- **One question.** Each has a `requestState` of its own that can't be guessed. It works once, and only for the same call with the same arguments. An answer to one question is no answer to the next.
- **What was asked.** After the answer the window is read again and the step is judged again. Everything the step was judged by has to be what it was: the control, the kind of risk, and in its window every word, field, tick, choice and selection. Only a clock may go on, if it is no part of what is asked. Otherwise the yes doesn't count. The person is asked once more, about what is there now, and the question begins with "Something changed since your yes, so once more". If it changes again meanwhile, nothing is done, and the agent is told that the yes was for something else.

## 4. While the person thinks

- The agent keeps its place in that app. Another agent waits a minute and is then told that a question to the person is open. Other apps are free.
- No list of options is left open: it would have the person's keyboard. It is closed before they are asked and opened again after a yes.
- A stop or a cancelled call ends the wait at once. The card in the chat stays until PurePoint takes it away, because this version of MCP has no way to take a question back. An answer to it does nothing.

## 5. Knowing that the client is PurePoint

Built on the Mac, in `crates/mac-app` (`introduce.rs`, `signature.rs`) and `app/mac/src/callers.rs`, and switched off: `SINCE` there names no version of PurePoint yet, because none that is out starts its daemon as the second point below asks. PurePoint's `main` does since [#815](https://github.com/2witstudios/PurePoint/pull/815), and it is in no release yet: 0.21.1 is older. Until `SINCE` names one, nobody is vouched for, and every question goes to thirdhand's window. On Windows none of it is built. What follows is the plan it was built by. What is marked [tested] was tried on a hosted Mac with macOS 26.7.3 and PurePoint 0.21.0, as it is delivered ([run 52047872295](https://github.com/2witstudios/thirdhand/actions/runs/52047872295), branch `pu/mac-gate`).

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

The first two are PurePoint's to build, and thirdhand can't check the second from outside. So it takes introductions only from a version of the app that has both. It hasn't been tried with the real app yet: before `SINCE` names a version, the three ways are tried again and each must be refused.

One thing no introduction closes. PurePoint counts a process it can't trace to an agent as the person, for example one started through `launchctl` or `ssh localhost`, and its contract says so. An agent with a full shell can answer the real daemon that way.

## 6. thirdhand's own window on Windows, and what it can't keep out

The window takes a click only from the person's own mouse, pen or finger. A click that another program made, a message sent to the window, a key, and UI Automation all answer nothing. A key the person was already typing doesn't either. On hosted machines each of these ways is tried against it, and first against an ordinary form, where it has to press a button.

**The limit: a program with the person's own rights.** Windows keeps apart what belongs to different people, not what one person runs. The ways above don't answer the question, and the window doesn't take a click while something lies over it. But such a program can go around it:

- write into thirdhand's memory, or load code of its own into it
- end thirdhand, or start a changed copy of it
- show a window that looks like thirdhand's, so that the person presses something they don't understand
- do the thing itself: work the other app directly, without thirdhand

So the question holds back an agent that uses thirdhand's tools, and stray clicks and keys. It doesn't hold back a hostile program that already runs as the person. No window of ours could, and running thirdhand with more rights than the person has would only make it a better target.

**Not tested yet:**

- **A real click on Allow.** Hosted machines have no real mouse. It is on the owner's list of checks by hand.
- **Remote Desktop.** Whether a click made at the other end counts as the person's isn't known. If it doesn't count, nobody can say yes that way until there is another way to answer.
- **People who use only the keyboard, or software that clicks for them,** can't say yes here yet. For them every question ends as a no.
