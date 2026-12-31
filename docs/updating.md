# Exchanging thirdhand for another version

What the shared code (`crates/server`) does for it, and what each platform still has to do. How the Mac exchanges its app comes with that app.

## What holds

- **Never in the middle of something.** `Want::Leave` waits up to 20 s for a moment without calls and questions. After that nothing new begins, for 2 minutes at most, even if whoever asked keeps the connection. `thirdhand status` then says "updating" and which process asked.
- **A stop outlives it.** Any program can delete the note that says so. The process that runs knows of the stop all the same, and writes the note again before it leaves or quits. If it can't, it does neither. Once it has ended, the note is all there is (see below).
- **An agent goes on with the next process.** A call that was under way is never repeated by itself. The agent hears that it isn't known whether it was done, also when a question was open in its chat.
- **Nobody starts it by accident.** After it ended, only a request of an agent starts it again, and no `ping` or notification that a client sends by itself. A process that takes the connection and doesn't answer is given up on after 8 s.

## What to know

- One call that takes longer than 20 s makes an update fail with "an agent is using this computer just now". Nothing has changed then; try again.
- The same goes for `back`: if agents keep it busy for 20 s after the person's yes, the person is asked again the next time.
- Any program can ask for `back`, and the person sees a question each time. There is no pause after a no yet.
- "Allow until it closes" and "for this job" end with the process, so the person is asked again after an update.
- A program of the same person can delete the note while thirdhand isn't running at all. Then the stop is gone.

## What is missing on Windows

A release has `thirdhand-windows-x64.zip` and `thirdhand-windows-arm64.zip`, signed by nobody for now. They bring the C runtime with them, which a new Windows may not have. There is no `thirdhand update` or `back` there yet: for a newer version, run `install.ps1` again. It ends the process that stays, gives the old programs another name, which Windows allows while they run, and puts the new ones in their place. Then it starts the new one, so that an older one which was only just starting finds its name taken and ends. Where there is no desktop, as over SSH, that can't be done, and the installer says so. The first tries of thirdhand lay in another folder (`%LOCALAPPDATA%\thirdhand`) and were never released. They are ended and set aside too, but one that starts later than the new one ran there would stay until Windows is signed out of. Each agent's own `thirdhand mcp` goes on from the old file and joins the new process. The old files go the next time, or by themselves if no agent runs them.

The claims about updating are for the Mac. `app/windows` joins agents to the next process, and has none of the rest:

- **Stop doesn't reach the other running copies.** All copies share one note, `~/.thirdhand/stopped`, which each reads only when it starts. A yes to go on in one copy takes away what would stop another at its next start. `Host::stopping_also` and `Host::look_at_note` are there for it, with a note for each copy. Then the stop key also needs a way to tell the person that another copy couldn't be told: `thirdhand stop` says so, the key can't yet.
- **`quit` can end the process before the last answers are out.** It begins nothing new, closes open questions, and waits for the steps under way, 3 s at most before it ends itself: keys and buttons are let go and the front is given back. But then the process ends at once. It has to serve each connection to its end first, as on the Mac. If it is ended by force, or a step takes longer than that, an app keeps the front that was lent to it.
- **An app can come forward by itself just after the last step.** While thirdhand runs, it sends such an app back: up to 750 ms after the front was given back, and up to 5 s after a step from behind. Once it has ended nobody does, and what the person types next goes to that app. How often that happens isn't measured yet.
- **`thirdhand mcp` checks the person, and not the program** at the other end of the pipe. While thirdhand isn't running, another program of the same person can take the pipe's name. `GetNamedPipeServerProcessId` says which it is. PurePoint, which joins the pipe itself, does check the program.
- **A copy outside the installer's folder has a pipe of its own**, named after its path, so an agent finds the next version only in the same place. The installed one has one name for good, and also answers to the name that versions up to 0.3.2 had.
