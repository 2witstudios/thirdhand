# A real yes: the plan

Not built. Today an agent that has the tool can run `store`, `upload` and `fill` without anyone's yes; only the skill's text tells it to ask. This has to change before the tool is offered to anyone but its owner. It is built after submitting is designed (HAND-6.6), because that asks too.

**How it asks.** `app-store mcp` offers the same commands as MCP tools, and asks the person through PurePoint's question that only they can answer ([docs/questions.md](../../docs/questions.md)). It works out the changes, asks, looks again after the yes, and goes on only if they are still exactly those. The code stays inside, bound to that one question, and no agent sees it. A chat takes one line of 300 characters, so the tool asks one question per change, each with its whole line, and sends nothing before all of them have a yes. If a line doesn't fit, or there are more than five, it doesn't shorten them: it stops, as it does for a client that can't ask. Then it says that the person has to run the command in their own terminal, with their own key file. The key must therefore be added to PurePoint only for `app-store mcp`, which has no way to act without asking. Today's form, `--program`, takes any command and is no longer offered.

**What it asks about.** `store`: each change, and whether the app is on the store. `upload`: the app, version, build number and the package's fingerprint, because a number is used up. Submitting: the app, version, build, and when it goes out. `fill` asks about what reaches people or can't be taken back:

- giving a build to a TestFlight group, with the group's name, because its testers get it at once;
- the encryption answer, a legal statement that can't be changed for that build;
- taking out pictures, because Apple's copy may be the only one.

The rest of `fill` stays with a version nobody outside sees, and the question before submitting covers it. `build` asks when `signing = "cloud"`, because Xcode can add a certificate to the account.

**Whom it believes.** Not whoever says it is PurePoint. PurePoint starts this tool itself and gives it the key, so a client without the key can't do anything at Apple, and one that has the key wouldn't need this tool to do harm. That is the reason to take the answers of a client that brought the key and names the extension. It holds only if agents can't get the key another way, and two ways have to be tried first: reading the environment of a running tool, which macOS may show to the same user, and replacing the tool's program, which today lies in a build folder that agents can write to. If either works, the key has to come over a pipe, or the program has to be installed and signed.

**What it needs.** `crates/server` can't be used without the engine: its host holds an `Engine`, its tools are `look` and `act`, and its questions are the engine's types. The parts for messages, for a call that waits, and for the question and its answer have nothing to do with the engine otherwise. They would move to a crate of their own that takes the tools and the question's words from whoever uses it. `crates/server` and `app-store` would both build on it.
