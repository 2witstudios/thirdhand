# A real yes

`app-store mcp` is built and tested on the practice copy, and can't be used yet: PurePoint has to hand over the key by a pipe, and the program has to come installed and signed (below). Until then an agent that has the tool as a command can run `store`, `upload`, `fill` and `submit` without anyone's yes; only the skill's text tells it to ask. This has to change before the tool is offered to anyone but its owner.

**How it asks.** `app-store mcp` offers the same commands in two MCP tools, `look` and `run`, and asks the person through PurePoint's question that only they can answer ([docs/questions.md](../../docs/questions.md)). Every command that changes something works in three steps:

1. **Plan.** It reads everything once: the brief, its texts and pictures, the package, and what Apple has.
2. **Ask.** One question, before the first write, tells all that the plan replaces, sends, states, hands out or uses up. A no, or no answer, means that nothing was sent.
3. **Act.** It carries out that plan and nothing else. The brief stays in memory. Files are sent from a copy that was fingerprinted while it was made and that no other program can open by a name. When Apple shows a value that would be replaced and wasn't in the plan, somebody else changed it meanwhile: the tool stops, says so, and plans anew when it is run again.

It gives and takes no code. A question offers only "once": nothing that goes to Apple is allowed for a job or for good. A chat takes one line of 300 characters. What doesn't fit comes in numbered parts, all of them asked before anything is done, and nothing is cut short. If one sentence is too long, or there are more than five parts, it stops, as it does for a client that can't ask. Then it says that the person has to run the command in their own terminal, with their own key file. The key must therefore be added to PurePoint only for `app-store mcp`, which has no way to act without asking. Today's form, `--program`, takes any command, and is no longer offered once this can be used.

**What a question tells.** All of them name the app as Apple names it, because a brief can name any app that the key reaches; only `build`, which doesn't ask Apple, names the bundle ID.

- `fill`, whenever there is something to write: whether Apple makes the version, how many texts and settings, pictures and orders of pictures are replaced, how many empty places are filled and pictures added, that App Review gets the demo account, the encryption statement, and each TestFlight group that gets the build. Whatever isn't empty and would become different counts as replaced, whoever wrote it, "none" and "no" included.
- `store`: each change of price, countries and content rights, and whether the app is on the store. A state this tool doesn't know counts as on its way there.
- `build`: what it signs with, that the project's own scripts run on this Mac, and with `signing = "cloud"` that they can read the key file and that Xcode can add a certificate to the account.
- `upload`: the version and the number it uses up, the TestFlight groups that get every build, and the package's size and fingerprint. What is in the package this tool doesn't check, and the question says so.
- `submit`: the version and build, the store's names for the app, when it goes out and to how many at once, whether it was taken back or rejected before, what else is in the submission, and where the person can read the texts and pictures as Apple has them. If anything in the version changes after that, also a part that the brief leaves alone, nothing is submitted.

Looking (`check`, `compare`, `status`) asks nobody, for any app that the key reaches.

**What gets into a question.** This tool's own words, numbers, codes that passed a strict check (a version, a build number, a bundle ID, a country, a price), and names as Apple has them. A name stands in quotes. A quote in it, or a sign that nobody would see, is written out as `<U+0022>`, so that it can't go on as if it were the tool's words. Nothing else of the brief gets in, not even a file's name, so nothing has to be quoted from it.

**What was replaced** is kept before the first write, and read back: a new file for each run in a folder that only this tool uses (`~/Library/Application Support/app-store/kept` on a Mac, `~/.local/state/app-store/kept` on Linux, `%LOCALAPPDATA%\app-store\kept` on Windows). The folder has to be the person's alone and no link. If it can't be kept, nothing is sent. A picture that is taken out stays in the app's library at Apple, and the file has its name and ID. A program that runs with the person's own rights can still delete these files.

**Secrets have one use each**, and their names say which: one that ends in `KEY` signs, one that ends in `DEMO_NAME` or `DEMO_PASSWORD` goes to App Review as just that. The brief can't give one another use. The demo account is shown nowhere and not kept, the old one included. A password that somebody wrote into the review notes is kept as it stands.

**What leaves this machine.** Pictures and films from the brief's folder only, never through a link, and only if they begin as one. The token and the key file go only to the system's own programs, by their full path and with a clean environment.

**Whom it believes.** Not whoever says it is PurePoint. PurePoint starts this tool itself and gives it the key, so a client without the key can't do anything at Apple, and one that has the key wouldn't need this tool to do harm. That is the reason to take the answers of a client that brought the key and names the extension. It holds only if agents can't get the key another way. Two ways are known, and both have to be closed first:

- **The key can be read from a running tool's environment.** Tried on macOS 27 with a made-up secret: `ps eww`, run as the same user, shows the whole environment, also of a program signed ad hoc with the hardened runtime. Linux normally shows it too, under `/proc` (not tried). So the key and the demo account come over a pipe that is read once at the start, never as a variable or an argument: file descriptor 3, with one JSON object such as `{"ASC_KEY": "…"}`. A key in a variable isn't taken. The one exception stays the key file for Xcode, during a build signed in the cloud.
- **A program in a build folder can be replaced** by anyone who can write there, and that is where the tool lies today. It has to come installed and signed, and PurePoint has to check the signature before it hands over a key.

This raises the cost for a program that runs with the person's own rights. It isn't a wall: such a program can also read the key file itself, if the person leaves it lying there, and an agent with a full shell can answer PurePoint as the person (the end of docs/questions.md).

**What it needs.** The crate `asking`: messages, a call that waits, and the question with its answer, without the engine. It takes the tools, the question's words and the answers it offers from whoever uses it. `crates/server` builds on it already, and `app-store mcp` will.

**When something ends early.** A cancelled call, or a client that is gone, ends an open question at once and sends nothing more to Apple, also when the cancel names the request that the question came back to. A write whose answer got lost is told as one that may have arrived, and what Apple has is looked at before anything else is sent. A build that Xcode has begun goes on to its end. One command that changes something runs at a time; looking is always possible.
