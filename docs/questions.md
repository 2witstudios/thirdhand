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

## 3. What a yes is for

- **One question.** Each has a `requestState` of its own that can't be guessed. It works once, and only for the same call with the same arguments. An answer to one question is no answer to the next.
- **What was asked.** After the answer the window is read again and the step is judged again. The app, the window's title, the kind of risk and the whole name of the control have to be what they were. For keys, so do the control they go to and what is selected. Otherwise nothing is done, and the agent is told that the yes was for something else.

It isn't for the rest of the window. If a message's text changes while its Send button stays, that isn't noticed, unless the same call filled it in: those fields are read again first.

## 4. While the person thinks

- The agent keeps its place in that app. Another agent waits a minute and is then told that a question to the person is open. Other apps are free.
- No list of options is left open: it would have the person's keyboard. It is closed before they are asked and opened again after a yes.
- A stop or a cancelled call ends the wait at once. The card in the chat stays until PurePoint takes it away, because this version of MCP has no way to take a question back. An answer to it does nothing.

## 5. Knowing that the client is PurePoint

Not built. Until it is, nobody is vouched for, and every question goes to thirdhand's window. On the Mac it comes with `app/mac`, behind `Who`. What follows is the plan; what is marked [to test] hasn't been tried.

**Never by process ID.** The system gives numbers out again. Between looking one up and checking its signature, the program behind it can end or turn into another. `Peer::process` is for showing, not for trust.

**By audit token.** The kernel makes one for each process. It holds the process ID and a version that changes whenever the number is given out again or the process runs another program, so a token never comes to mean something else.

1. Take the token of the other end from the connection itself, when it is accepted: `getsockopt(SOL_LOCAL, LOCAL_PEERTOKEN)`. Whether the kernel notes it when the peer connects, or looks the process up when asked, decides if this is safe [to test: connect, hand the socket to a child, end, and ask]. If it looks up, use XPC, where the kernel puts the sender's token on every message and `xpc_connection_set_peer_code_signing_requirement` has the system check it.
2. `SecCodeCopyGuestWithAttributes` with `kSecGuestAttributeAudit` gives the running code of that token.
3. `SecCodeCheckValidity` against a designated requirement written into thirdhand: Apple's chain, a Developer ID certificate, PurePoint's team and its identifier.

       anchor apple generic
         and certificate 1[field.1.2.840.113635.100.6.2.6] exists
         and certificate leaf[field.1.2.840.113635.100.6.1.13] exists
         and certificate leaf[subject.OU] = "<team ID>"
         and identifier "<the daemon's identifier>"

4. Refuse it if it isn't running with the hardened runtime, or has `get-task-allow`, `disable-library-validation` or `allow-dyld-environment-variables`: another program could then put its own code inside.
5. Anything that fails means not vouched for. The question goes to the window.

Two things stand in the way, and no signature solves them:

- **The other end isn't PurePoint.** PurePoint starts `thirdhand mcp`, and that relay is what connects. Its signature is thirdhand's own, whoever started it. Either PurePoint connects to the host's socket itself, which the first line of [`link`](../crates/server/src/link.rs) allows already, or the relay has to vouch for its parent, which is weaker. The first is better.
- **PurePoint's daemon and its command line are one program, `pu`,** and agents may run it. A signature says "this is `pu`", not "this is the daemon the person started". An agent could start a second one with a home of its own, and answer there. The daemon needs an identifier of its own that no agent's command has, or has to be the one that `launchd` started for the person.
