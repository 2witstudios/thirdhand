# Questions to the person

Before a risky step the person is asked. This page says where, what counts as their yes, and how thirdhand can know that an answer is theirs.

## 1. Where the question goes

| Who calls | Where | How long |
|---|---|---|
| A client that is vouched for ([`Who`](../crates/server/src/host.rs) says `speaks_for_person`), and names the extension `dev.purepoint/person-only` | in the chat of the agent that called, by way of PurePoint | 10 minutes, and half a minute for its word to arrive |
| Everyone else | in thirdhand's own window | 1 minute, and longer while the person is at it |

In the window the minute doesn't run out while the person's focus is in it, since whoever answers with keys or has it read out needs longer. A minute after the focus has gone, or five minutes after the question came, it ends without an answer. A window that can't say where the focus is ends after the minute. Windows come up one at a time, and the time of one that waits for another runs all the same: it can be over before anyone has seen it, or soon after. Then nothing is done, and the agent hears that nobody answered.

Any program can name the extension. That alone changes nothing.

A client that is vouched for also says which rules hold for its agent (`dev.purepoint/caller`), with **every request to use a tool, also the one that brings an answer**, and hears which of them counted and how often (`dev.purepoint/used`). This computer's own rules are one more layer. If that is missing, or anything in it can't be read, nothing is done: a rule that was left out could have been a "never". An answer that comes this way, or from a client that isn't vouched for any more, doesn't count, and the call that waited for it ends as if the person couldn't be asked. **The newest rules hold**: from the answer on, every step that isn't done yet is judged by the rules that came with it, the one that was asked about included. So a "never" that the person sets while a question is open counts at once, and a yes doesn't pass it. What they allowed in this call stays allowed, and a rule that counts once has counted. From everyone else rules are ignored, since any program can write itself some. A message with the same key twice in one object is refused, whoever sent it: only the last would be read, and the other could be the rule that says no. [The contract](contract.md) §6 has the rules.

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

Built on the Mac, in `crates/mac-app` (`introduce.rs`, `signature.rs`) and `app/mac/src/callers.rs`, and switched off: `SINCE` there names no version of PurePoint yet, because none starts its daemon as the second point below asks. Until one does, nobody is vouched for, and every question goes to thirdhand's window. On Windows none of it is built. What follows is the plan it was built by. What is marked [tested] was tried on a hosted Mac with macOS 26.7.3 and PurePoint 0.21.0, as it is delivered ([run 52047872295](https://github.com/2witstudios/thirdhand/actions/runs/52047872295), branch `pu/mac-gate`).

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

One thing no introduction closes. On a Mac the delivered daemon takes answers at the computer only from PurePoint's app, which proves itself. But a phone may answer too, and PurePoint's contract says that an agent with a full shell can confirm one of its own, through `launchctl` or `ssh localhost`. That phone then answers the real daemon.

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

## 7. Windows: the person's phone signs the answer

A plan. None of it is built, and nothing here has been tried but the example at the end.

On Windows nobody is vouched for. PurePoint takes a program there that it can't trace to an agent for the person, and an agent can start one with a scheduled task. So its word that the person answered isn't enough, whoever signed the program. Instead thirdhand writes the question, the phone signs the answer, and thirdhand checks that. PurePoint only carries both. It can hold them back, and it can't make a yes.

"base64url" is without `=` at the end. Names in `code` are matched letter by letter. A field that isn't known, one that is missing and a key that stands twice each make the whole message wrong.

### The question

thirdhand writes it once, as JSON in UTF-8 of at most 16,384 bytes. These bytes are **Q**. They travel in base64url, and nobody writes them anew on the way.

| Field | What it is |
|---|---|
| `v` | `1` |
| `id` | 32 bytes from the system's random numbers, in base64url. New for each question |
| `computer` | the PC's name, at most 60 characters |
| `heading`, `words` | what thirdhand's own window says, `words` line by line. Who asked is only what PurePoint says, so that line begins with "PurePoint says it was asked by:" |
| `offers` | `["once"]` or `["once","job"]` |
| `seconds` | how long it is open, 600 at most |
| `ends` | when that is, in seconds since 1970. Only for showing |

- **On the way out** Q is in an `elicitation/create` as in part 1, with `"_meta": {"dev.thirdhand/question": "<Q>", "dev.thirdhand/keys": ["<key ID>", …]}`. The keys are those of the connected phones. Its `message` is always "An agent needs your leave. Answer on your phone, or in thirdhand's window on the PC." thirdhand sends it only to a client that names the extension `dev.purepoint/signed-question`. Any program can name that, and gains nothing by it.
- **The phone** decodes Q and shows `computer`, `heading` and all of `words`, as plain characters: no links and no formatting, and marks for what nobody sees, as in PurePoint's `exactly`. It cuts nothing. A yes can be pressed only once the end has been in view. If anything in Q is wrong, it shows no question. `job` is called "Allow until it closes".
- **In the PC's chat** the card has no answer to give. It says where to answer, and can ask thirdhand to raise its window.

### What is signed

**A** is 56 bytes:

| Bytes | |
|---|---|
| 22 | `dev.thirdhand/answer/1` in ASCII |
| 1 | `00` |
| 32 | SHA-256 of Q, as it was decoded |
| 1 | `01` for `once`, `02` for `job` |

The signature is ECDSA over P-256 with SHA-256 of A, as r and s, 32 bytes each, big-endian. A library that hashes by itself is given A, not its hash. The phone's **key** is its public point, uncompressed, 65 bytes that begin with `04`. Its **key ID** is SHA-256 of these 65 bytes, in base64url.

- **A yes** is `{"action": "accept", "content": {"allow": "once"}, "_meta": {"dev.thirdhand/signed": {"key": "<key ID>", "signature": "<base64url>"}}}`. thirdhand puts A together from its own Q and the word in `allow`. It counts only if the word was offered, the key is connected now, and the signature is right. `dev.purepoint/answered-by` means nothing here.
- **A no** is `{"action": "decline"}` and needs no signature, as it lets nothing happen. The agent doesn't hear that it was the person's: "The person couldn't be asked, or said no."

The key is made for this alone, not the one the phone has for PurePoint's mesh. It is in the Secure Enclave, only on this device, and only while the phone has a passcode. Each signature needs Face ID, Touch ID or the passcode (`privateKeyUsage` and `userPresence`), so a notification on a locked phone can open the question and not answer it.

### What a yes from the phone is for

What part 3 says holds: one question, once, and the step is judged again. Besides:

- **`job` is this connection**, 12 hours at most, as in part 2. thirdhand can't tell PurePoint's agents apart here, so PurePoint opens a connection of its own for each agent's job. The words say that it is for all who come through this connection.
- There is no `always`, and no rule comes from an answer.
- **What the client says of its agent only makes things stricter.** `dev.purepoint/caller` is read, and if it can't be, nothing is done. Its "never" and "ask" count, and so does a level below this PC's own. Its "allow" and a higher level don't.
- **It can't** connect a phone, end the person's stop, change the version, or turn on "Never ask me". That takes the window.

### The end of a question

The window shows the same question and stays as long as the phone's. **The first answer that counts ends it in both places**, and so do the 600 seconds by the clock that nobody can set, a stop, a cancelled call, a client that is gone, and thirdhand's own end. Taking a phone off ends its part. After that nothing counts: thirdhand forgets `id` before it does the step.

- thirdhand says the end with the notification `notifications/dev.thirdhand/ended`, `{"id": "<id>"}`. PurePoint takes the card away and sends the call again at once with `{"action": "cancel"}`. If the window's answer was a yes, the step is done when that has come, or not at all after 10 seconds.
- An answer that is wrong is none. The question goes on in the window, and the phone isn't asked again.
- One question is open at a time, on the PC and on its phones. After a no or no answer, the same question from the same connection isn't put again for 10 minutes, and gets the same answer.

### Connecting a phone

1. The person begins on the phone. It makes the key and shows the **code**: the first 10 bytes of SHA-256 over `dev.thirdhand/connect/1`, `00` and the key, in base32 (RFC 4648), as four groups of four.
2. PurePoint calls `dev.thirdhand/connect` with `{"key": "<the 65 bytes in base64url>", "name": "<at most 40 characters>"}`.
3. thirdhand reckons the code from the key it got, and shows it in its own window, by part 6's rules: "Connect a phone that may answer for you? Only if your phone shows this code now." Each group has a tick of its own, and **Connect** can be pressed once all four are ticked. The name is shown as what the phone calls itself. After "Don't Connect" no such window comes for 10 minutes, unless the person asks for it with `thirdhand connect`.
4. All phones connected until then get `notifications/dev.thirdhand/phones` with the names and key IDs of all, whenever one is added or taken off. That helps only if PurePoint passes it on. `thirdhand status` lists them too.

PurePoint's own list of confirmed phones counts for nothing here: an agent can get one onto it. Taking a phone off needs no question.

### After a restart

thirdhand forgets the phones when it ends, unless the person ticks **"Keep it after a restart"** as they connect one. It isn't ticked before, and below it stands the price: "A program that gets administrator's rights on this PC could then add a phone of its own."

**The list is kept where only an administrator can write**, and Windows itself asks before it is written. A file of the person's own won't do, since each of their programs can change it. These don't help either:

- **The TPM** keeps a key from being copied, and lets any program of the person's use it.
- **A list that the phone has signed** shows a change, and not an exchange: a program can put its own list there, signed by its own phone, and after a restart thirdhand knows of no other.

How:

- The place is `HKEY_LOCAL_MACHINE\SOFTWARE\thirdhand\<the person's SID>`, one value for each phone. The SID is the one thirdhand reads of its own process, as `reg.exe` can run as another account. It is written by Windows' own `reg.exe`, by its full path from `GetSystemDirectoryW`, started with `runas`. thirdhand itself never runs as administrator: its folder is the person's to write, and whatever lay there would get those rights too.
- thirdhand takes the list, at its start and right after it was written, only if that key and `SOFTWARE\thirdhand` both belong to Administrators (`S-1-5-32-544`), SYSTEM (`S-1-5-18`) or TrustedInstaller, and nobody else may write there. Writing is setting a value, making a key or a link below it, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, and the general rights that hold one of these. CREATOR OWNER (`S-1-3-0`) may stand there only for what is made below. If any of it is otherwise or can't be read, no phone is connected by it, and `status` says why.
- **At each start with a list that counts, thirdhand shows a note on the screen**: which phones can answer here, and whether "Never ask me" is on. It asks nothing and goes by itself.
- The tick isn't offered if thirdhand runs as administrator, if Windows lets administrators' programs through without asking (`EnableLUA` or `ConsentPromptBehaviorAdmin` is `0`), or if its question comes on the ordinary desktop, where some programs may press it (`PromptOnSecureDesktop` is `0`). Nor with [Administrator protection](https://learn.microsoft.com/windows/security/application-security/application-control/administrator-protection/) on, until that was tried.
- Where the list wasn't written, as when the person says no or Windows refuses a user who isn't an administrator without asking, thirdhand says: "This phone can answer until thirdhand ends. Windows didn't let it be kept."
- A phone that was taken off doesn't count from then on, and Windows asks once more to take it off the list. If the person says no to that, thirdhand says that it is back after a restart.

**The limit.** Microsoft counts this question of Windows' as a help and [not as a wall](https://www.microsoft.com/en-us/msrc/windows-security-servicing-criteria). As Windows comes, some of its own programs get these rights without a question, and there are known ways to misuse them. "Always notify", or an account that isn't an administrator's, closes those. An agent that runs as administrator can write the list. And any program can start the same `reg.exe` with a phone of its own: Windows' question names `reg.exe` and not who started it, and somebody who has just seen it from thirdhand may say yes. So thirdhand's window says before it: "Windows asks once now. Say no whenever it asks this and you aren't connecting a phone." The note at each start shows such a phone, and doesn't stop it.

**"Never ask me"** for a PC is a choice in thirdhand's window on that PC, by hand, and kept in the same way with a tick of its own. thirdhand then says yes once to each question, for every program that connects, since it can't tell them apart, and the window says so. A "never" in any rule still refuses. Connecting a phone, ending a stop and going back a version are still asked. `status` says that it is on, and turning it off needs no question.

### Tests

Each has a planted fault that it has to notice.

| What comes | What has to happen |
|---|---|
| the example below | taken, with its key connected and its Q open |
| the same with another byte in Q, A, the key or the signature | nothing is done |
| `job` with a signature for `once`, or a word that wasn't offered | nothing is done |
| a right signature by a key that isn't connected, or was taken off while the question was open | nothing is done |
| an answer to the question before, or to one of another PC | nothing is done |
| the same answer twice | the step is done once |
| one after the 600 seconds, with the PC's clock set back | nothing is done |
| one after the window's no, after a stop, after a restart | nothing is done |
| the window's yes and the phone's at the same moment | the step is done once |
| `answered-by: person` without a signature | nothing is done |
| a client that says `full`, "allow", or "Never ask me" | the person is asked as before |
| a client that says "never" | refused, also with a right signature |
| a field too many in Q, a key twice, 16,385 bytes | the phone shows no question |
| `words` with a change of direction, a line break, a link | the phone shows marks and plain characters |
| a yes on the phone before the end was in view, or without Face ID or passcode | no signature |
| a key exchanged on the way while connecting | the two codes differ |
| Connect with three ticks, by a program's click, or by a key | nothing is connected |
| a list that the person's own programs can write, one whose key belongs to the person, one that lets them change its rights alone, and one that is damaged | no phone is connected, and `status` says so |
| a list with a phone, at the start | the note names it |
| `reg.exe` refused, by the person or by Windows | the phone is connected until thirdhand ends, and thirdhand says that it isn't kept |

By hand, on a real PC and iPhone: connect, answer from another network, restart, answer again, and take the phone off.

**An example** for both sides, made with a key that was thrown away. The signature was made with OpenSSL. That CryptoKit's `rawRepresentation` has r and s in this order isn't in Apple's documentation, so the phone's side checks it with this. Q is one line:

```json
{"v":1,"id":"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8","computer":"Office PC","heading":"An agent wants to do this in Mail:","words":["Click “Send”.","It sends something.","PurePoint says it was asked by: Release notes"],"offers":["once","job"],"seconds":600,"ends":1798502400}
```

| | |
|---|---|
| SHA-256 of Q | `d28854e8364a8e12c367e635f4da0569a8164867d499d73fb94dbfc8a698bf05` |
| A, for `once` | `6465762e746869726468616e642f616e737765722f3100d28854e8364a8e12c367e635f4da0569a8164867d499d73fb94dbfc8a698bf0501` |
| key | `BEAwYPYqovwkPLrV80zK9XR7L7cYtgU6txGoSTRs4WZ6RG9VpADC_ywx-s6CFHvCu0JP8PgaraPbeDaOYVQepUc` |
| key ID | `0gi_JXK3mPzDkX1NLYl4NZVAFOPsgy_1t9y-1HR9caQ` |
| code | `XXL6-KHQV-JSLP-WZVY` |
| signature | `rgjSa47gHH16PeE8zhgXv81vGeUC9wBl2Y75B6qcjED_z8g0eIyx57TKVHCaEWq0QObPgjNhRgWATVT19ZfJcQ` |
