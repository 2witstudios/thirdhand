# A real yes

`app-store mcp` is built and tested on the practice copy, and can't be used yet: PurePoint has to hand over the key by a pipe, and the program has to come installed and signed (below). Until then an agent that has the tool as a command can run `store`, `upload`, `fill` and `submit` without anyone's yes; only the skill's text tells it to ask. This has to change before the tool is offered to anyone but its owner.

**How it asks.** `app-store mcp` offers the same commands in two MCP tools, `look` and `run`, and asks the person through PurePoint's question that only they can answer ([docs/questions.md](../../docs/questions.md)). It works out the changes, asks, looks again after the yes, and goes on only if they are still exactly those. It gives and takes no code. A question offers only "once": nothing that goes to Apple is allowed for a job or for good. A chat takes one line of 300 characters, so the tool asks one question per change, each with its whole line. `store` sends nothing before all of them have a yes. `fill` asks when it comes to a step that needs one, so what the first yes was for is done even if the second question gets a no. If a line doesn't fit, or there are more than five, it doesn't shorten them: it stops, as it does for a client that can't ask. Then it says that the person has to run the command in their own terminal, with their own key file. The key must therefore be added to PurePoint only for `app-store mcp`, which has no way to act without asking. Today's form, `--program`, takes any command, and is no longer offered once this can be used.

**What it asks about.** `store`: each change, and whether the app is on the store. `upload`: the app, version, build number and the package's fingerprint, because a number is used up. Submitting: the app, version, build, and when it goes out; after a rejection also that a new review starts, and what else is in the submission. `fill` asks about what reaches people or can't be taken back:

- giving a build to a TestFlight group, with the group's name, because its testers get it at once;
- the encryption answer, a legal statement that can't be changed for that build;
- taking out pictures, because Apple's copy may be the only one: how many, and in which place.

The rest of `fill` stays with a version nobody outside sees, and the question before submitting covers it. `build` asks when `signing = "cloud"`, because Xcode can add a certificate to the account, and because the project's own scripts can read the key file while it builds.

**Whom it believes.** Not whoever says it is PurePoint. PurePoint starts this tool itself and gives it the key, so a client without the key can't do anything at Apple, and one that has the key wouldn't need this tool to do harm. That is the reason to take the answers of a client that brought the key and names the extension. It holds only if agents can't get the key another way. Two ways are known, and both have to be closed first:

- **The key can be read from a running tool's environment.** Tried on macOS 27 with a made-up secret: `ps eww`, run as the same user, shows the whole environment, also of a program signed ad hoc with the hardened runtime. Linux normally shows it too, under `/proc` (not tried). So the key and the demo account come over a pipe that is read once at the start, never as a variable or an argument: file descriptor 3, with one JSON object such as `{"ASC_KEY": "…"}`. A key in a variable isn't taken. The one exception stays the key file for Xcode, during a build signed in the cloud.
- **A program in a build folder can be replaced** by anyone who can write there, and that is where the tool lies today. It has to come installed and signed, and PurePoint has to check the signature before it hands over a key.

This raises the cost for a program that runs with the person's own rights. It isn't a wall: such a program can also read the key file itself, if the person leaves it lying there, and an agent with a full shell can answer PurePoint as the person (the end of docs/questions.md).

**What it needs.** The crate `asking`: messages, a call that waits, and the question with its answer, without the engine. It takes the tools, the question's words and the answers it offers from whoever uses it. `crates/server` builds on it already, and `app-store mcp` will.

**When something ends early.** A cancelled call, or a client that is gone, ends an open question at once and sends nothing more to Apple. A build that Xcode has begun goes on to its end. One command that changes something runs at a time; looking is always possible.
