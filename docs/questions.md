# Questions to the person

Before a risky step the person is asked. This page says where, what counts as their yes, and how thirdhand can know that an answer is theirs.

## 1. Where the question goes

| Who calls | Where | How long |
|---|---|---|
| A client that is vouched for ([`Who`](../crates/server/src/host.rs) says `speaks_for_person`), and names the extension `dev.purepoint/person-only` | in the chat of the agent that called, by way of PurePoint | 10 minutes, and half a minute for its word to arrive. Planned: then it rests, for 8 hours in all (part 4) |
| Everyone else | in thirdhand's own window | 1 minute, and longer while the person is at it |

In the window the minute doesn't run out while the person's focus is in it, since whoever answers with keys or has it read out needs longer. A minute after the focus has gone, or five minutes after the question came, it ends without an answer. A window that can't say where the focus is ends after the minute, and so does the one on Windows, which takes no key yet. Windows come up one at a time, and the time of one that waits for another runs all the same: it can be over before anyone has seen it, or soon after. Then nothing is done, and the agent hears that nobody answered. On Windows a window behind a question that is open on a phone wouldn't be seen for up to 10 minutes. So that one is refused at once: part 7, "Another question is open".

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
- If the app hasn't introduced its daemon yet, `why` goes on with what helps: opening PurePoint, or its Settings › Computer use if it is open already. The daemon can have run before the app, as after `pu daemon start`, and the app introduces only one that it started itself.
- It says nothing of the question, the window or the page. Whoever isn't vouched for would learn there what they may not read.
- Only an introduction that PurePoint's app sent itself changes the reason. Any program can send one, and would choose what the person reads.
- **A client that doesn't read holds nothing up.** The question waits 0.1 s at most for the news to be written. News that comes later than the answer isn't sent any more. The same goes for a question to its own chat: the call goes on listening for the person's stop while that waits to be written. If the call is over by the time the client reads again, it gets the answer in place of the question. A cancel from such a client may not be read, since nothing more is read from it either; the stop, the 10 minutes and the client's end do end its calls.
- `seconds` counts from then on, also while another question is up. It takes longer while the person's focus is in the window.
- Nothing says that the window has closed: the call goes on or ends. And nothing is told of macOS's permission for one app, which the person gives on the Mac itself. The agent's answer says that.

A client that is vouched for says which rules hold for its agent (`dev.purepoint/caller`), with **every request to use a tool, also the one that brings an answer**, and hears which of them counted and how often (`dev.purepoint/used`). This computer's own rules are one more layer. If that is missing, or anything in it can't be read, nothing is done: a rule that was left out could have been a "never". An answer that comes this way, or from a client that isn't vouched for any more, doesn't count, and the call that waited for it ends as if the person couldn't be asked. **The newest rules hold**: from the answer on, every step that isn't done yet is judged by the rules that came with it, the one that was asked about included. So a "never" that the person sets while a question is open counts at once, and a yes doesn't pass it. What they allowed in this call stays allowed, and a rule that counts once has counted. **Of a client that isn't vouched for the rules count only where they are stricter.** They are layers beside this computer's own, and of the layers the strictest counts, so they can take away and never give. What it says was allowed for good (`kept`), and which agent and job it is, counts for nothing: any program can write itself some. It too hears which of its rules counted, and nothing is done if they can't be read or are more than 500 with their layers: each may be looked at for each of the others while the agent has the app. A message with the same key twice in one object is refused, whoever sent it: only the last would be read, and the other could be the rule that says no. [The contract](contract.md) §6 has the rules.

The words in a chat are PurePoint's contract, [`person-only-questions.md`](https://github.com/2witstudios/PurePoint/blob/main/docs/reference/person-only-questions.md), matched letter by letter. A chat takes one line of at most 300 characters. A question that is longer goes to the window whole; it is never cut to fit. The window shows the first 1000 characters of a step's name, and says how many more there are.

## 2. What is a yes

Only `accept`, with a word in its content that the question offered, such as `"allow": "once"`, and `"dev.purepoint/answered-by": "person"` in its `_meta`. PurePoint takes `_meta` out of whatever an agent sends.

| What came back | The agent hears |
|---|---|
| their yes | the step's receipt |
| `decline` with the person's name on it | The person was asked and didn't allow it. |
| `timeout`, or nothing in time | The person was asked and didn't answer in time. Planned: where a question can rest, it rests first (part 4). |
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

In thirdhand's own window nobody keeps an "always" or a "never". On a Mac the third button there is **"Allow until it closes"**. On Windows the window has no such button yet (part 7), so each yes there is for one step. A yes by the Mac's third button holds until the program that asked disconnects, and **12 hours from that yes** at the latest, since some programs stay connected for weeks. Another connection begins with nothing, also from the same program. The 12 hours are measured twice: by the clock on the wall, and by one that nobody can set and that goes on while the computer sleeps. Whichever says 12 hours first ends the yes. If the two disagree by more than a minute on how long ago it was, somebody set the clock, forward or back, and the yes has ended: nobody could say any more how long ago it was given. On a platform without the second clock the button isn't offered.

The question says whether it can be had (`Question::for_job`), and `server::longer` has the words for the button and the window. It can be had for a new app, a new website or one button that isn't known. A window that has the button then says "at most 12 hours". **One without it says nothing of a yes that holds longer**: whoever reads of one would take their "Allow" for it. The same goes for the sentences that tell what a lasting yes would be for (`Question::told`). "A yes for this job is one to this button also with other things filled in", or "until it closes", stands in the chat and in the Mac's window. "“Always” is for all files right in that folder, on this website" stands in the chat alone.

A yes for a job is looked up before each step and not once for the whole call. So a step asks anew if the yes ended while the steps before it were done.

The person's stop ends every yes of this kind, wherever it was said, and every call that is running, also if they let agents go on right after. What such a call had left isn't done.

PurePoint shows the same question only once after a no or after no answer: asked again, it gives the same answer at once, until the person writes something in that chat. So an agent that tries again hears of the no without the person having been asked a second time. What comes after `again` is no such question: part 4.

## 3. What a yes is for

- **One question.** Each has a `requestState` of its own that can't be guessed. It works once, and only for the same call with the same arguments. An answer to one question is no answer to the next.
- **What was asked.** After the answer the window is read again and the step is judged again. Everything the step was judged by has to be what it was: the control, the kind of risk, and in its window every word, field, tick, choice and selection. Only a clock may go on, if it is no part of what is asked, and a page may call itself something else, such as "(2) Inbox": on its tab and its window too, for a step in that page, only if all of the page is told, and only if the name has no sum, file or address in it and doesn't say whom something is for or what a sum is for. Its website, what the address field shows and which tab is selected still count. Otherwise the yes doesn't count. The person is asked once more, about what is there now, and the question begins with "Something changed since your yes, so once more". If it changes again meanwhile, nothing is done, and the agent is told that the yes was for something else.

## 4. While the person thinks

- The agent keeps its place in that app, for the 10 minutes at most. Another agent waits a minute and is then told that a question to the person is open. Other apps are free.
- No list of options is left open: it would have the person's keyboard. It is closed before they are asked and opened again after a yes.
- A stop or a cancelled call ends the wait at once. The card in the chat stays until PurePoint takes it away, because this version of MCP has no way to take a question back. An answer to it does nothing.

### A question that nobody answers rests

A plan, and one part of it is built: **a client that names `dev.purepoint/resting-question` is told that its question is over**. Today a question ends after its 10 minutes and doesn't rest.

- **No released client names it before it can do all of this part**, resting too. A later thirdhand takes the name for all of it, and sends `rests`, a question with nothing in it to answer. For a client that names `dev.purepoint/signed-question` alone nothing is sent yet: the change that brings part 7's phones has to send it `ended` too.
- Each question to it has its `dev.thirdhand/id`. If it ends without an answer and no request of the client's is out for it, thirdhand sends `ended` with `time` or `stopped`, as below. A request with the question's `requestState` then gets the call's result, which is kept until the connection ends or its place is needed.
- Nothing is sent after an answer or a `notifications/cancelled`. A request that crosses the end gets the result, and `ended` can come before it.
- `stopped` stands for every end but the time, for now also for a computer that was locked: part 7's `locked` isn't sent yet. The result says which it was.
- `rests`, `again` and `dev.thirdhand/over` aren't sent or understood yet. A client that doesn't name the extension gets what it always did.

The person may be asleep. So a question in the chat, or on the phone as in part 7, can be answered for **8 hours** from when it was first asked, by the clock that nobody can set. But it is **open for 10 minutes at a time at most**, and rests in between. A yes would otherwise be for what the window said last night, whoever carries it could hold it back until it suits them, and the app would be shut for every other agent all night. In thirdhand's own window alone, where nothing goes to a chat or a phone, all stays as it is: a minute, and then it is over.

**Only for a client that can do it**: one that names `dev.purepoint/resting-question`, on Windows too. `dev.purepoint/signed-question` alone doesn't say it. The first version of part 7 has no resting at all. For every other a question ends after its 10 minutes, as today. PurePoint's rules for a question that is asked again, for more questions after no answer and for the 16 in one call don't count one that comes after `again`: it is always shown. Its `timeout` means that the question rests. In the chat the half minute for its word to arrive still counts. On Windows the 600 seconds are strict.

**While it rests** there is nothing to say yes to. thirdhand keeps the call at the step it had come to. The agent's place in the app is free, and so is thirdhand's window. An update doesn't count such a call as one that runs. What was done before the question isn't done again.

**When it rests.** thirdhand answers the request that waits with a question that has `"dev.thirdhand/rests": {"id": "<id>", "why": "<word>"}` in its `_meta`, and nothing in it to answer. If none waits, it sends the notification `notifications/dev.thirdhand/ended` with the question's `id` and `"how": "rests"`. Each question has its `id` in its `_meta` for this (`dev.thirdhand/id`), or as part 7 has it.

| `why` | |
|---|---|
| `time` | its 10 minutes are over |
| `busy` | another question has the place, and can't be put off. thirdhand's window has one place, and on Windows the phones share it. In chats each question has its own |
| `app` | another agent is at work in the app, and still was after a minute |
| `long` | the question is too long for the chat |
| `locked` | the computer is locked, and the step can't be asked about or done like that. [Below](#a-locked-computer) stands when it rests and when it is refused |
| `screen` | Windows is showing a screen of its own, such as its question for an administrator |
| `saver` | a screen saver is running on a computer that isn't locked. A word of its own, since the person's words are chosen by it |
| `old` | the computer was unlocked just now, or a screen saver ended, and the page may still be old. Also when a page is too busy to say whether it is up to date. [Below](#a-locked-computer) stands when that is over |
| `undrawn` | the browser isn't drawing the page, or it can't be told whether it is, on a computer that isn't locked, for example because its display is off. That can last for hours, so it isn't `old` |

A new question begins at rest if it is `busy` or `app`, or `locked` where only the client can't show it. A step that can't work behind the lock is no question at all. One that is too long for the chat is in thirdhand's window first, for its minute, and then rests with `long`.

**Once the person opens it**, PurePoint sends the call again with its `requestState` and `{"action": "cancel", "_meta": {"dev.thirdhand/again": "<id>"}}`. thirdhand takes the agent's place in the app again, reads the window, and judges the step anew, by the rules that came with `again`. One of these comes back:

| What thirdhand finds | What comes back | What the person sees |
|---|---|---|
| all that the step was judged by is as it was | the question, open for 10 minutes | the question |
| something else is there now | the question as it is now. In the chat it has `"dev.thirdhand/changed": true` in its `_meta`, and on Windows a line of its own in Q, so that it is signed too | "The window has changed since. This is the question now:", and that. The words are PurePoint's in the chat, so they take none of its 300 characters |
| the step can't be done any more, as the app, the window or the button is gone, and the computer isn't locked | the call's result, with `"dev.thirdhand/over": "gone"` in its `_meta` | "There is nothing to ask any more. What it was about is gone." |
| a rule says "never" by now | the same, with `"never"` | "There is nothing to ask any more. A rule forbids it now." |
| it can't be asked now | `dev.thirdhand/rests` once more, and why | "Another question is open. Answer that first.", "Another agent is using this app. Try again in a moment.", "This question is too long to show here. Answer it at your computer.", "Your PC is locked. This can be asked once it is unlocked." (on a Mac, "Your Mac"), "Windows is showing a screen of its own. This can be asked once it is gone.", "A screen saver is running. This can be asked once it has ended.", "This page may still be old. Try again in a moment.", or "Your PC may not be drawing this page now, for example because its display is off. This can be asked once it does." |

- **`again` itself never does a step.** The person pressed "Open", and may want to say no. If a rule allows the step by now, or "Never ask me" was turned on, it is asked about all the same, this once, and offers `once` alone.
- **What the person opens goes first.** A question that is open and that nobody opened goes to rest at once, if it is in the way. Three can't be put off, and then the one that was just opened gets `busy`: one that was opened itself, one that is in thirdhand's window alone, and one whose window the person is at. On Windows any program can send `again` for a question of its own, and so send away one that nobody opened. That costs an answer and never makes a yes.
- PurePoint sends `again` only if it has no request out for this question, with the newest `id` and `requestState`. Whoever opens it meanwhile, on another phone, gets the question that comes. **An `again` that doesn't fit is refused and changes nothing**: it ends no question. Nor does one fit that comes without rules or with some that can't be read, where they are needed, or from a client that isn't vouched for any more. The question stays at rest.
- **Refused means a JSON-RPC error** with `"dev.thirdhand/refused": true` in its `data`, never a result. PurePoint gives it to nobody as the end of the call: the agent's call goes on waiting, and the card stays as it was.
- **What ends an open question first counts**: an answer, or the 10 minutes. A yes that comes later is none, and is answered with `dev.thirdhand/rests`, a new `id` and a new `requestState`. The person reads "That was too late. Open it again." While a newer one of the same question is open, a late yes is refused and changes nothing. A no counts whenever it comes.
- A yes counts at once or not at all. It is never kept for later.
- A question that was opened just before the 8 hours end keeps its 10 minutes, and is over then. Each question has 8 hours of its own, also the next one of the same call.
- **Until it is opened, the person sees fixed words**: "A question is waiting. Open it to see what it is." The buttons are "Open" and "Don't allow". Once a question rests, none of its words are shown any more. They are notified once for a question, and not each time it is opened.
- **At the computer** thirdhand lists the questions that wait. One that the person opens there is judged anew like any other, and is asked in thirdhand's window, for 10 minutes. What came of it reaches PurePoint by `ended` with `window`, as in part 7, on the Mac too.
  - **It keeps the `id` and `requestState` that PurePoint has.** If `again` comes for it meanwhile, that gets `rests` with `busy` and new ones, and the question at the computer goes on under these. The person reads "This question is open at your computer." `ended` names the newest `id` that PurePoint was sent.
  - **It is judged by the last rules that came.** The yes counts only by those that come with `ended`: a "never" in them refuses.
- An agent has one question, open or at rest. Where nobody can say which agent it is, its connection counts as one. A computer has 32.

**What ends it, and what the agent hears.** Nothing is done at that step then.

| | The agent hears |
|---|---|
| their no | as in part 2 |
| the 8 hours | The person was asked and didn't answer in time. |
| the step can't be done any more, or a rule says "never" | what it hears of such a step at any time |
| the person's stop | Stopped by the person. |
| the agent is stopped, its call is cancelled, or its program gives the call up | nothing, as it isn't waiting any more |
| the client is gone | nothing |
| a second question of the same agent: that one ends | Another question of yours is waiting for the person. Wait for that first. |
| the 33rd of the computer: that one ends | Too many questions are waiting on this computer. |
| thirdhand ends: a restart, signing out, an update | from PurePoint: "thirdhand ended while its question waited. Nothing was done at that step. The steps before it may have been done, so look first." |

The last is PurePoint's to say, since no request is out that thirdhand could answer. It says so only if the last it heard of the question is that it rests. Any other time it isn't known whether something was done.

**How the agent hears it while no request is out.** thirdhand sends `ended` with the newest `id` and `"how": "time"` or `"stopped"`. If PurePoint has no request out for this question, it then sends the call once more, with its newest `requestState` and `{"action": "cancel", "_meta": {"dev.thirdhand/ended": "<id>"}}`, and gets the call's result, with the receipts of the steps before the question. This never does a step: by then the result is only words. thirdhand keeps it until the connection ends or its place is needed for another call. One with an older `requestState` is refused and changes nothing. If a request is out, such as an `again` that crossed the end, that one gets the result, and there is no second.

**After `ended` with `time` or `stopped` the call is over for PurePoint, whatever comes back**, also a refusal. If no result comes, because of an error, a refusal or a connection that is gone, the agent hears from PurePoint: for `time` "The person was asked and didn't answer in time.", for `stopped` "Stopped by the person.", and after each "Nothing was done at that step. The steps before it may have been done, so look first."

**Whoever stops the agent or gives up its call while the question rests** has PurePoint send `notifications/cancelled`, with the ID of the request whose answer brought the question or `dev.thirdhand/rests`, whichever came last. If a request for this call is out, such as an `again` on its way, it names that one. That ends the call at once, and thirdhand forgets it. PurePoint ends the card itself as it sends this, and waits for no word from thirdhand. An `again` after it gets an error and brings no question.

The card stays and says what became of it, also for the two ends that are the likeliest by morning: "Nobody answered within 8 hours. Nothing was done at that step.", and "thirdhand was restarted while this waited. Nothing was done at that step."

**What PurePoint has to do.** It keeps the agent's call for the 8 hours, and a question that rests counts as use: neither the end of a copy that nobody used nor a limit of its own for answers ends it sooner. The time limit that it gives the agent's program for a tool is longer than the 8 hours. If a program can't be given one, its question ends when it gives up, and the card says so. Whether each program keeps so long a limit has to be tried.

**The limits:**

- A question that rests is only in thirdhand's memory, so that nothing on the disk can bring one back or change it.
- A program with many connections can fill the 32. The list at the computer shows how many wait, and the person can end them all there.
- **A locked computer** has a part of its own, below. Until that is built, a question rests with `locked`, thirdhand never unlocks anything, and does nothing on the lock screen or at a prompt for a password.

**Tests.** Each has a planted fault that it has to notice.

| What comes | What has to happen |
|---|---|
| a yes for a question that rests | nothing is done, and it can be opened again |
| the same while a newer one is open | refused, and that one stays open |
| a question for a client that doesn't name the capability, unanswered | it is over after 10 minutes |
| `again` with the window as it was, after a `timeout` | the person is shown the question |
| `again` where the question is over 300 characters now | `long`, and it can be answered at the computer |
| `again` without rules, or from a client that isn't vouched for any more | refused, and the question stays at rest |
| a refused `again`, then the right one | the question comes, and the agent has heard nothing in between |
| opened at the computer, `again` from a phone, then a yes in the window | done once |
| opened at the computer, a "never" set meanwhile, then a yes in the window | nothing is done |
| a no for a question that rests | it is over |
| `again` after 7 hours, with the window as it was, with another text in it, and with the button gone | the question, the one that is there now marked as changed, and "gone" |
| `again` once a rule allows the step, and once one says "never" | it is asked about, with `once` alone; "never" |
| `again` after 8 hours, with the computer's clock set back | no question |
| `again` twice at once | one question, and it stays open |
| `again` with an old `id` or `requestState` while the new question is open | refused, and that question stays open |
| `again` in a call whose first step was done before the question | that step isn't done a second time |
| another agent, while a question rests | it can work in that app, and ask |
| `again` while a question is open that nobody opened, and while one is that can't be put off, each of the three | that one rests; `busy` |
| the computer locks between the question and the yes, for a step that needs the front | nothing is done, and it rests with `locked`; the yes doesn't count once it is unlocked |
| an update, while a question rests | it doesn't wait |
| the person's stop, a cancelled call or the client's end, while a question rests, then `again` | nothing is asked |
| the 8 hours or the person's stop while a question rests, then the call with `dev.thirdhand/ended` | the call's result, with the receipts of the steps before the question; no step is done |
| the same with an older `requestState` | refused, and the right one still gets the result |
| `ended` with `time`, then another call takes the place of the result, then the call with `dev.thirdhand/ended` | the agent hears PurePoint's sentence for `time`, and its call is over |
| an `again` that crosses `ended` with `time` | it gets the call's result, and PurePoint sends no second request |
| the agent is stopped while an `again` is out | `notifications/cancelled` names the `again`; the call and the card are over, and no question stays open |
| `notifications/cancelled` for the request that brought the question, and for the one that brought `rests` last, also where the question began at rest; then `again` | the call is over, and `again` gets an error and no question |

### A locked computer

A plan in two parts. None of it is built. "On a locked Mac" is for thirdhand 0.3.0. It is built and released by itself, with "Old pages on a Mac", and waits for the rows named there alone. "On a locked PC" is for the first Windows release, and isn't built before those of Windows 11 are in.

#### On a locked Mac

What hosted Macs say, with macOS saying itself that the screen is locked (macOS 15: run 52403041824, macOS 26: run 52403153101):

- **Nothing could be read**: 0 of 10 looks each at the test form, Chrome and Safari. That a text had changed, and that a sheet or an alert was open, didn't show either. TextEdit and Finder, looked at once each, gave nothing.
- **What was found before the lock is of no use behind it.** A press on such a button and a look at such a text fail with the error -25202, and the form heard nothing. No old text came back.
- **A yes that came after the lock, or after the display went off, did nothing**, also not later when the display woke. The answer named the lock.
- **The form is read again within 0.8 s** of the display waking. Whether what is read then is true, in a web page above all, isn't measured.

What this doesn't say: Electron was readable awake in only 1 and 2 of 10 tries, Chrome on macOS 15 in 2 of 10, and a SwiftUI window in none, so their rows prove little or nothing. The display going off counted as locked at once on these Macs, and ended without a password when it woke. How a person's own Mac does that isn't measured, and neither is unlocking with a password.

**For 0.3.0 this is certain, whatever other runs say.** They could only loosen it later:

- While the Mac is locked nothing is read, asked or done. The agent hears "The Mac is locked. Nothing can be read or done until it is unlocked.", as an error, and never that an app has no window.
- A question that was open or at rest stays, and is dealt with as the table below says of a step that can't work there. Nothing found is never "gone" while it is locked.
- **A check after a yes has to find the thing itself.** An answer that isn't marked as failed doesn't say that anything was read.
- What the part on a locked PC says of a question in a chat, of `dev.purepoint/locked-question` and of a setting in PurePoint isn't built for it.

**After unlocking, a screen saver and the display coming back, 0.3.0 has the 3 seconds of "Old pages on a Mac", and waits for no number.** Whether they are always enough isn't measured, and `docs/known-limits.md` says so. The rows for it, and whether Safari needs longer, come with 0.3.1.

- **No page is read or used** while the Mac is locked, a screen saver runs or the display is off. Each of these is a break in being in sight, so the 3 seconds begin anew after it, in Safari too.
- **If a page of Safari's can still be old after those 3 seconds**, 0.3.1 has a longer time after unlocking or a screen saver and `old` for such pages, as "Old pages" below says, with "This Mac was unlocked just now". The system then has to tell thirdhand of each lock and screen saver. Nothing is read or done in such a page until that time is over.
- If it can't be old after them, the lock needs nothing more. What "Old pages on a Mac" asks for stays.
- **A page can also be old with nothing locked.** That is measured, and holds 0.3.0: see "Old pages on a Mac".

#### Old pages on a Mac

**With nothing locked, Chrome tells old text on a Mac too, and a step then presses a button that has become another one.** Measured on hosted Macs with macOS 15 and 26 (run 52437220106), with a page that changed by itself while it was out of sight. A busy page is one whose script ran for 0.5 s or 2 s just as it was looked at. Half of the rounds began with a look, and half with the step.

| Chrome, unlocked | busy page: first look old | busy page: wrong button pressed | idle page: first look old | idle page: wrong button pressed |
|---|---|---|---|---|
| the window stays covered by another app's | 20 of 20 | 40 of 40 | **4 of 4** | **8 of 8** |
| it was covered, and is in sight again | 20 of 20 | 40 of 40 | 1 of 4 | 0 of 8 |
| it was minimised, and is just being brought back | 20 of 20 | 40 of 40 | 4 of 4 | 0 of 8 |
| the display was off, and is on again | 20 of 20 | 40 of 40 | 0 of 4 | 0 of 8 |

- **The idle rounds are few**: 8 for each row, 4 of them with a look first. They show that it happens, and not how often. A 0 there doesn't show that it can't.
- **The first row is thirdhand's ordinary work from behind.** Nothing in thirdhand has a covered page drawn on a Mac, as its own window does on Windows.
- **Safari: no old look in 28, and no wrong press in the 56 rounds that count.** 48 of them were after minimising, and 8 were idle ones after the display was off. In those 8 the page called itself visible when it changed, so they say nothing of a hidden page.
- **Safari is not measured with its window covered, nor in sight again after that.** The trial didn't count those 96 rounds, 48 of each, as it couldn't show that the window was hidden all the while. Nor is a busy page in Safari after the display was off: in those 40 rounds it wasn't busy.
- Not measured either: Electron, Firefox, a frame of another website, and a page while its display is off.

**0.3.0 has two rules against this**, and both are built. The sign that would do more comes with 0.3.1, or earlier if its first small trial is good:

- **Covered, minimised, with the display off, or not known: refused.** That holds for each kind of page. If it can't be told whether a window is in sight, it isn't.
- **Just back in sight: 3 seconds.** A page counts as in sight only once its window has been in sight for 3 seconds without a break. It is one rule for every browser whose pages are used, Safari too. The number comes from the rows of Chrome's kind and isn't measured for Safari. thirdhand waits that out itself and then looks anew, also before a step and after `front`. What it had read before isn't used, and a step is judged by the new look. If the window goes out of sight meanwhile, the time begins anew. If thirdhand can't tell how long it has been in sight, the time begins then.
  - **A change of tab begins them anew.** When another tab's page comes into view in a window, by the agent or by the person, that page was out of sight until then, though the window wasn't. If it can't be told since when it has been in view, they begin then.
  - **Another page in the same tab begins them anew too**, on the Mac. A browser can have kept it from before and show it as it was, as with Back and Forward. A reload doesn't.
    - **Not after the agent's own click in the page, or its Return there or in a field**, or each link would cost 3 seconds. That holds if the page comes within 2 seconds, the person has touched nothing from 2 seconds before the step on, and the page is none of the last 500 that thirdhand saw in any window. While the person types in another app, a link is therefore waited for: 10 of 10, about 3.2 s each, and else 0 of 10. That was in a trial, with links within one website (run 52470313425). In the release run, with nobody typing, 0 of 10 were waited for within one website and 0 of 10 to another one, in Safari and in Chrome, on macOS 15 and 26 (run 52512028946).
    - **Open:** a page that the person had open and no agent has read, if the agent goes back to it by a button in the page itself. thirdhand takes it for a new one. That is from the code, and not measured. It is a known limit of 0.3.0, and its row comes with 0.3.1.
    - **Measured on what 0.3.0 ships**, in Safari and in Chrome, on macOS 15 and 26, with the same counts on both (run 52512028946). For each browser and system: Back 24 rounds, 4 for each of six ways, by the agent, by the person and past the hands; Forward 8 rounds, 4 by the agent with the browser's button and 4 by the person with the key; Back by the person to a page that no agent had read, 7 rounds. No page was told old, and no press was wrong. Without the rule, in Chrome alone, on each system 2 rounds for each of the eight ways: 15 of 16 looks after the step were old, and 3 presses were wrong. In Safari it wasn't taken out in this run, and in an earlier trial nothing was old without it (run 52480100943), so nothing shows that Safari needs it. For the unread page it wasn't taken out in either browser.
    - **What it costs in Safari:** its page doesn't answer while its script is busy, and that counts as a break. A page that was busy for 1.5 of every 4 s was told in 7 of 30 looks on macOS 15 and 3 of 30 on 26, and in 29 of 30 without the rule. In Chrome it was 29 of 30 with it (run 52470313425). It is a known limit of 0.3.0, and the mend comes later.
  - **What counts for a page that was hidden**, on a Mac and on Windows: every old look and every wrong press, as long as its script is busy for less than 3 seconds. Hidden is one that comes by Back or Forward, was minimised or covered, was made ready ahead, or was in another tab. That the screen is as old too, or that it is old only while its script is busy, excuses only a page that was in sight all along. The row for Back did go wrong on the Mac, so the 3 seconds begin anew there, as above. **One exception, for the Mac's 0.3.0 alone:** a page made ready ahead is a known limit there and doesn't hold up the release. What mends Back doesn't catch it if the agent's own click opens it. It isn't measured: 10 rounds on each macOS were tried, but the script was done before the look in all of them, so they show nothing (run 52470313425). `docs/known-limits.md` says so.
- **What stays open in 0.3.0: a script that is busy for longer than 3 seconds** after the page is back. So does a page that is busy while it is in sight, as below. The page can then still be old, thirdhand doesn't notice, and nobody is asked. `docs/known-limits.md` says so, with what a person can do.
- **A frame of another website that is scrolled out of sight** is open in 0.3.0 too. By Chromium's source it sends no changes for as long as that lasts, so no time closes it, though the page around it is in sight. It isn't measured. `docs/known-limits.md` says so, and its row and what mends it come with 0.3.1.
- **The sign, from 0.3.1 on:** a page of Chrome's kind is then told or acted on only when it is shown to be up to date, right before the look and right before the step, and a busy page is refused however long it is busy. What shows it comes from the browser, about this very page, and answers this very question, not an earlier one. Nothing the website does can make it. A frame of another website needs its own, or isn't told and nothing is done in it.
- **A refusal comes before anybody is asked**, if the page is out of sight by then or can't be told to be in sight. Nothing lifts it, as with "Old pages" below.
- **After a yes the page is looked at again**, with the 3 seconds if it was out of sight meanwhile. If it is still out of sight then, the yes is used up and nothing is done. The question rests with `old`, or is over if the client can't do that. So does a question that is opened at such a moment.
- **What the agent hears** of a step: "This page isn't known to be up to date. Nothing was done." Then comes the way on, the first of these that fits: "The display is off. It has to wait until it is on.", "Begin with a `front` step to have it there." if its window is minimised, "A piece of its window has to be in sight, and the person can move what lies over it." if others cover it, and else "Look again in a moment." `front` isn't named for a covered window: the front is only lent, so the person's window lies over the page again before it has been in sight for 3 seconds. Of a minimised browser it brings back one window, if all of them are minimised. In a look it is "A window of this app has no page that can be read: it isn't known to be up to date.", with the same way on.
- **The kind of page is told by what it answers**, never by a list of browsers or versions. A page goes on only in a case that was measured for its kind, with rounds that count and none of them old. The one exception is Safari back in sight, with the 3 seconds. **Each other case is refused**, also in a kind that was good in another one, and so is each kind that wasn't measured.
- **Which sign is still open.** One is being tried: asking the browser what lies at a place in the page, in an order that only an answer from the page itself can bring about. A version that answers in another way counts as not known. The trial runs on today's Chrome, on a build of Chromium's main branch and on an app built on Electron, and has Safari covered as well. The sign is taken only after 200 rounds for each case in which it said that the page is up to date, with none of them old. How often it refuses a page that is true is told beside it, with its number: a sign that never says yes would pass otherwise.
- **A page that writes its changes only when it is drawn** (`requestAnimationFrame`) has a row of its own. Out of sight it can go by the new state already while its button is still the old one, and the sign can't see that. One that has just come back in sight may answer before it has written its change. If the row fails for a covered page, that stays refused with the sign too, and if it fails for one that has just come back, the 3 seconds stay beside the sign.
- **The release run shows the 3 seconds at work**, on macOS 15 and 26: Chrome's window is covered or minimised, its page changes, the person brings the window back, and then the agent looks and presses, in 10 rounds each. The same with a tab in the background that changed: the agent goes to it in 40 rounds, and in 20 the person leaves the tab and comes back. Each script is busy for 0.5 s or for 2 s. None of them may go wrong, and without the rule the same rows have to. So it was, on both systems (run 52512028946). A page that stays covered is another row: also after `front`, nothing may be pressed there at all. The 3 seconds cover the busy scripts that were tried, of 2 s at most, and are no measure of how long websites are busy.
- **One test of that run was red**, on macOS 15: 1 of the 25 in "What every platform has to do", "waiting ends at the first event, or on time". On macOS 26 all 25 were good. It broke off while it set up its two apps: within 10 s the second one's window hadn't come over the first one's. So it says nothing about waiting, neither good nor bad. The 25 were run 5 more times on macOS 15, on the same code, and all were good each time, this one too (run 52521578543). The rows for pages are a step of their own, and none of them was red.
- **Firefox in sight** gets the same rows. It works in 0.3.0 only if they are good in time, and is refused otherwise. The release doesn't wait for it.
- **Safari's covered pages stay refused** until they have rows that count, which come with 0.3.1. In sight again after that, and busy after the display was off, Safari has the 3 seconds, and gets rows for both. Steadily in sight, idle and busy, it gets rows for 0.3.0, as no round has shown that yet either.
- **A web view inside another app**, such as a message in Mail, wasn't measured. It gets rows of its own, with a small test app that shows a WebKit view: in sight and covered, idle and busy. A case whose rows aren't good in time is refused in 0.3.0. The release doesn't wait for them.
  - **Only the web view is refused.** The rest of that app goes on as before, such as Mail's list, its buttons and its menus. A look tells it, and says where the web view is: "A web page in this window isn't told: it isn't known to be up to date." A step in the web view gets the sentence for a step above.
  - **What acts in the web view is a step in it**, and is refused like one, also if it begins elsewhere: a key while the cursor is there, and a menu item that works on what has the cursor, such as Paste or Delete. In Mail the text that is being written may be a web view itself.
  - **A button outside that acts on what the web view shows**, such as Send, goes on. Its question doesn't quote the page as known. It says that what is in the message couldn't be told.
- **In a browser, beside a page that isn't known to be up to date**, Back, Reload, the address and closing are refused too, and nobody is asked, as on Windows.
- **Steadily in sight, idle and busy, 0.3.0 doesn't go out without the rows for Chrome and Safari:**
  - **Idle: no old look and no wrong press from 0.3 s after the change on.** Anything else holds up the release. By Chromium's source an idle page too can hold a change back for up to about 150 ms, and a person couldn't react faster either. Old looks and wrong presses before the 0.3 s are told apart, with their number, in the known limits. The 0.3 s were fixed before the numbers came, and stay whatever they say.
  - **Busy, and in sight all along: a known limit of 0.3.0, with its numbers, if the page is old only as long as its script is busy.** By Chromium's source it sends its changes only once the script lets go. A wrong press is possible then, and nobody is asked. If it is still old 0.3 s after the script has let go, that holds up the release. These 0.3 s count from the end of the page's last task of 50 ms or longer, or from the change if that came later. There is no second wait on top.
  - **Whether the change was painted already is counted apart.** One that wasn't is as old on the screen, for a person too. One that was painted and is still told as it was is worse than what a person sees, and the text has to say so.
  - **What counts is the age:** how long a state of the page was out of date when it was told or pressed. The page gives each state a number and a time, and logs the begin and end of each of its tasks itself.
  - **Two more rows.** A page that is idle otherwise and changes every 100 ms is never told or pressed more than 0.3 s behind. And a page with tasks of 40 ms and 10 ms between them counts as idle by the 50 ms above. If that one is old for longer than 0.3 s, it is decided anew before anybody calls it a known limit.
  - **The busy rows don't stop at the first wrong press:** 20 rounds each, busy for 0.5 s and for 2 s, so that the known limit has a real number. Each number stands with the rounds that were done.
  - These limits stand in the test before it runs.
  - **This is for the Mac's 0.3.0 and the first Windows release.** On both the sign closes it: on a Mac with 0.3.1, on Windows after the first release.
- **Whether a harmless question brings a covered page up to date** is tried in the same run, with idle pages that are only looked at beside it.

#### On a locked PC

What Windows Server 2025 and Windows 11 on ARM say, proven locked before and after each round, with the display on (runs 52399738245 and 52407889782):

- **Win32 and WinUI are read as they are, and steps from behind work.** A press, a value, a list, a tick and a row were done in 40 of 40 rounds each, on each system. The first look after a value, a list and a tick was true in 40 of 40, and after a text that the app changed by itself in 10 of 10. No step was told as failed. Some are told as not known, as they are unlocked.
- **Chrome and Edge show old text**: in 10 of 10 first looks each, and still after 8 s, against 0 of 10 unlocked. After a tick the look is one change behind, so two looks can agree on the old value. A value and a list aren't done there. A tick was done and told as failed in 4 of 4.
- **So nothing is done in Chrome and Edge while it is locked, a press and a row included.** Those two were done in 4 of 4, but the check after a yes would read old text.
- With Chrome's policy `WindowOcclusionEnabled` off everything from behind worked, in few rounds. What needs the front doesn't work anywhere.
- **Not measured, so refused**: WinForms, WPF, Electron and a WebView2 inside another app's window, with a text that changes behind the lock. An earlier run found that steps in WinForms and most of WPF work, but not whether they are read as they are. The same goes for any kind with the display off, Win32 and WinUI too: a locked PC turns it off by itself after a while. A look at those two then says at the top that it may be out of date.
- **The system has to tell thirdhand that the display went off or on**, as with the lock, and it is looked at right before each step. If it can't be told, it counts as off. _Windows tells it on an unlocked PC. Open: whether that can be relied on behind the lock too. To be tried. Without it this can't be built, and on a locked PC no step at all is done._

**Locking never allows more, and only a yes that knew of the lock counts.** The lock keeps out whoever stands at the computer. The person with their phone is somewhere else.

**What counts as locked.** The person's session is locked, isn't the one in use (another account is in front, a remote session was cut), or it can't be told, also where two signs disagree, but for the one case below. A remote session that somebody is working in isn't locked. Every kind of lock counts the same, by hand, after a pause or by closing the lid, since a system may not say which it was. It is looked at right before each step, not once for a call, and once more right after it.

| While it is locked | |
|---|---|
| Reading | by the same rules for apps and websites as when it is unlocked, and with the same questions. A web page gives no content at all today, and a kind that wasn't measured is read with a warning at the top, see "Old pages". There is no picture of the whole screen. A yes to such a question lets nothing but reading through while it is locked |
| A step that a rule says "never" to | refused, as always |
| A step in a page that isn't known to be fresh, see "Old pages" | refused before anybody is asked, whatever the setting below says |
| A step that can't work behind the lock: it needs the front, or this kind of control doesn't take it there, or that kind wasn't measured | refused before anybody is asked. The agent hears that the computer is locked and that this step has to wait until it is unlocked |
| Any other step, also one that nobody would be asked about otherwise | asked about, for exactly this step. Each has a question of its own |
| The lock screen, a prompt for a password, Windows' question for an administrator | never touched. thirdhand never unlocks anything |

The rows are gone through from the top, and the first that fits holds.

**Old pages.** Chrome stops drawing a page that nobody can see, and then tells it as it was. The guard and the person would both judge a page that is no longer there. So on a locked PC nothing is done in such a page, and nobody is asked about it, unless it is known to be fresh.

- **It holds for whatever draws that way, not for a list of browsers:** Chrome, Edge, apps built on Electron or CEF, and a WebView2 inside a window of another kind. A kind that wasn't measured counts as not fresh. The browser's own window, with its tabs and its field for addresses, belongs to it until it is measured by itself.
- **No sign of freshness is known yet.** That UI Automation says of the browser's window that it is on the screen is none: it says so locked or not. Until one is measured, no step is done in any page while the PC is locked. Two looks that agree are none, since both can be old.
- **Fresh is what Windows or the browser says, never the page.** A clock, a title or something that moves can be the website's own. The sign has to hold at the look, and again right before the step, also after a yes. One from earlier says nothing. The policy counts only if it was in force when this browser started. thirdhand never sets it, and never starts a browser anew for it.
- **Today a web page gives no content while the PC is locked**, in a browser or inside another app's window. Its address and its content have to come from the same page, since a rule for one website would else be judged by the address of another. Whether they do isn't measured, so it can't be told. The page's title is also that of the browser's window, so it is left out wherever windows are listed, and not only in a look at that one. The look says that the window is there, without the page's title, address or content, and: "This PC is locked. What this page shows can't be told until it is unlocked." The warning alone isn't enough to read it.
- **Once it is measured that the two always belong together**, the page is read, with this at the top: "This PC is locked. What this window shows may be out of date, and looking again doesn't help." The same stands over a look at any other kind that wasn't measured, which has no address to be judged by.
- **An old page proves nothing.** Waiting for a text, "it worked" and "it is gone" don't count there.
- **What the agent hears of a step** is an error, and not the person's no: "This PC is locked, and this page may be old. Nothing was done. It has to wait until the PC is unlocked."
- **A question that was asked before the lock** rests with `locked`, or is over if the client can't do that. A yes to it does nothing.
- **Nothing lifts this**: not Full, an "Always", "Never ask me" or "Agents may go on working while this PC is locked". The setting says so under it: "Web pages wait until it is unlocked."
- **Right after unlocking a page may still be old.** Nothing is read or done in it then, and nobody is asked. That isn't told as a lock. The agent hears, as an error: "This PC was unlocked just now, and this page may still be old. Nothing was done. Try again in a moment."
  - **One of two things ends it:** a sign of freshness as above, or a time after unlocking, measured with the window covered too, and written here with its number. _Open: neither exists yet. **This part can't be built before one of them does**, since without an end no page could be used again after the first lock._ If it is measured that the first look after unlocking is always true, the time is nought and this point falls away.
  - **The time runs from the moment thirdhand itself first saw the PC unlocked.** If it started later, or missed the unlocking, it runs from its start, or from when it could tell again. So it always ends, and at worst a page waits once for nothing. As long as it can't tell whether the PC is locked, that counts as locked.
  - **The system has to tell thirdhand of each lock and unlocking, and of each screen saver that begins or ends.** Looking before a step isn't enough: if the PC was locked overnight and nobody looked, it is as unlocked as yesterday, and the old page would pass for fresh. _Open: what tells it on Windows, for the lock and for the saver. To be tried._
  - **If the system can't tell it, or stops doing so**, the time starts anew at the first look after any gap in which thirdhand didn't look. From then on it looks by itself until the time is over, so that waiting for it isn't a gap again and it does end.
  - **The same time holds for every other kind that wasn't measured**, such as WinForms and WPF, until it is. The sentence says "this window" there in place of "this page".
  - **A question that is opened then** rests with `old`, and so does one that gets its yes then: the yes is used up and nothing is done. If the client can't do that, the question is over, and the agent hears the sentence above.
  - The same holds after a screen saver, until it is measured. The agent then hears "A screen saver ran until just now" in place of "This PC was unlocked just now". On a Mac, each of these sentences says "This Mac".
- **The limit:** an agent can take something from an old page, such as an amount, and write it in another app. Only the warning stands against that.

**The same happens on an unlocked PC once its display is off, and while a page that was hidden is busy.** Measured with Chrome and Edge 159 on Windows Server 2025 and Windows 11 on ARM (runs 52408892626, 52420024600 and 52429406837), with a page that changed by itself out of sight:

| The PC is unlocked, and | the first look was old |
|---|---|
| the window is covered, for 5 s or 60 s, also in a browser that started later, and where thirdhand's own window for such pages had gone in between | in 0 of 384, with a page whose script has nothing to do |
| it was minimised | in 0 of 80 |
| **it is covered, thirdhand brings the page back, and the page's script is busy** for 0.5 s or 2 s just then | **in 60 of 60 and 32 of 32**. A step pressed a button that had become another one in 60 of 60 and 32 of 32. The page was true once the script let go, after about 0.5 s and 2 s |
| **the display is off**, with the window covered or in sight | **in 8 of 8**, and still after 8 s. A step pressed a button that had become another one in 80 of 80 |
| the window is covered, and thirdhand's own window that keeps such pages drawn doesn't come (a planted fault) | in 60 of 60. A step pressed a button that had become another one in 60 of 60 |
| two windows of one browser, one covered and one in sight, with the same planted fault | the covered one in 56 of 56, the one in sight in 0 of 56. In the window in sight the browser's inner window was found and shown; in the covered one none was found |

- **So the rule holds there too:** nothing is read or done in such a page, and nobody is asked. It isn't told as a lock. The agent hears why, and for a step also that nothing was done. In a look it is "A window of this app has no page that can be read: …", with one of these:
  - "the display is off, so the browser isn't drawing it". Only if Windows itself says so: it tells thirdhand at the start how the display is, and then each time it goes off or on (`GUID_CONSOLE_DISPLAY_STATE`). Before it has said anything, it is "the browser isn't drawing it".
  - "its window is minimised, so the browser isn't drawing it". Mostly that is a second window, which stays as the person left it: thirdhand puts back only the one that it works in. It is also said of that one if putting it back didn't get it drawn
  - "its window is minimised and the display is off, so the browser isn't drawing it", if both are so
  - "the browser isn't drawing it", if it isn't known why
  - "it can't be told whether the browser is drawing it", if the page doesn't say which window it is drawn in, or Windows doesn't answer. The rest is the same: nothing of the page is told, nothing is done, and nobody is asked.
- **What a refused step says, whole:** "What is known of this page may be old: …. Nothing was done. A new tab may work; if its page isn't drawn either, it has to wait until its page is drawn." That promises nothing: with the display off, a new tab isn't drawn either. If its window is minimised, the way on is "Begin with a `front` step to have it there.", and if others cover it, "A piece of its window has to be in sight, and the person can move what lies over it." While the display is off as well, it is the waiting sentence, as `front` can't help then. In a browser whose pages are never told, it is "It is always so in this browser. Use … instead.", with those that work on this system. A look, a control that isn't found and a wait say that too, once each. If the page stopped being drawn between the look and the step, the agent hears "just before this step the browser stopped drawing the page, so what is known of it may be old. Nothing was done. Look again".
- **A question** whose page stops being drawn before the yes rests with `undrawn`, and so does one that is opened while it isn't drawn. The yes is used up and nothing is done. If the client can't do that, it is over, and the agent hears why, as above. The person's sentence is one for all of these, as it is chosen by `undrawn` alone, so it says no more than is true of each.
- **What tells it:** whether Windows shows the inner window that the browser draws the page in (`Chrome_RenderWidgetHostHWND`). **Not shown means not fresh.** It wasn't shown in any of the 128 rounds with an old page or a wrong button.
  - **It is the one that the very element lies in** that is read or pressed, found by going up from that element, and never by looking through the browser's windows: another tab, window or panel can have one that is shown. With two windows of one browser, going up led from each page to its own, in each of the 8 rounds where that was looked at, in UI Automation's raw view. The view that a look reads leaves the inner window out, so the page itself has to be asked for it. If none is found, or Windows doesn't answer, that counts as "not shown", but the agent hears that it can't be told. A list or another small window without one of its own counts by the page that opened it, and is refused if that can't be told.
  - **Before it refuses, thirdhand has the page drawn**, as today: it shows its own window for such pages, anew if need be, puts a minimised browser back, and looks again. In 280 of the 464 rounds with a true page the inner window wasn't shown at first, and in all of them it was within 19 ms after that. So the check costs nothing there.
    That belongs to the look that a call, or the check after a yes, begins with.
  - **It is looked at before each look and once more after it.** What was read of a page that stopped being drawn meanwhile isn't told.
  - **Right before the step itself, not shown means no step.** thirdhand may have the page drawn for the next try, but doesn't go on with this one. After a yes, the question rests with `undrawn`.
- **This is built before anything else of this part**, as a change of its own, since it is wrong today without any lock.
- **Shown doesn't mean fresh yet:** the inner window is shown at once, and the page is old until it has drawn. **That lasts as long as the page's script runs:** some 9 ms in an idle page, and 2 s in one that was busy for 2 s. So no fixed wait closes it. It comes each time thirdhand itself brings a hidden page back, not only when the display goes on again, and it is so today.
  - **Even an idle page needs longer on a busy computer.** With 50 ms of waiting after the inner window is shown, and every processor busy, 21 looks were old and 4 presses wrong in 374 rounds, though the page's own script was idle (run 52442196311, Chrome and Edge on both hosted systems). With the processors free it was 0 of 2,400. That 0 doesn't show that the 50 ms are what helps: with the wait taken out it was 0 of 600 there too.
  - **The first change doesn't close that**, which is its limit: it stops what is read or done in a page that isn't drawn, and not in one that is shown and busy.
  - **The second change needs a sign from the browser, about this very page,** that it is up to date, before each look and right before each step. Nothing the website does can make it: no title, clock or event of its script counts. It answers this very question and not an earlier one, and what is read afterwards holds whatever the page changed before the answer. A frame of another website needs a sign of its own, or isn't told.
  - **If no answer comes in time,** nothing is read or done, and nobody is asked. The agent hears: "This page is busy, and may be old. Nothing was done. Look again in a moment." That is said only of a page that is drawn. One that isn't goes first and keeps its own sentence. If it comes after a yes, the yes is used up and the question rests with `old`, or is over if the client can't do that. A question opened with `again` while its page is busy rests with `old` too.
  - **The first Windows release doesn't wait for it.** Until the sign is there, a page counts once it has been drawn for 3 seconds, and one that was in sight all along and whose script is busy is a known limit by the rule of "Steadily in sight" for the Mac: if it is still old 0.3 s after its script has let go, that holds up the release. With an idle page on a busy computer there is no old look and no wrong press, and none with a page that was hidden and whose script is busy for less than 3 seconds.
  - _Open: which sign, and how long to wait for it. One to try is to ask the browser what lies at the middle of the page. In a page that wasn't drawn, that made 120 of 120 looks true and stopped 120 of 120 steps by the old name. With a busy page it wasn't tried. Also open is whether the inner window is shown behind the lock where pages are true, with the browser's policy off._
  - **On a Mac** it is the same, also in an idle page whose window stays covered: see "Old pages on a Mac". There 0.3.0 refuses a covered page and gives one that is back in sight 3 seconds. The sign comes after it.
  - **A page that writes its changes only when it is drawn** gets a row of its own in the trial of the sign, on Windows as on a Mac.
- **Other kinds of app, on an unlocked PC with the display off.** Measured on both systems with the window in sight, 20 rounds for each kind (run 52423527780; Firefox, and what was covered as well, in run 52431126707), in which something in the app changed once the display was off:

  | | with the display off | so |
  |---|---|---|
  | Win32, WinForms, WPF and WinUI | 20 of 20 looks true, and 20 of 20 presses arrived, for each. The same with the window covered as well | they go on as today, without a check |
  | Electron | 20 of 20 looks old, and 20 of 20 wrong presses | the check. _Not shown yet: that it works as this rule has it. A first build refused all 20, but looked for the inner window in another way. The next one never found it, and so refused every page built on Chromium, those in sight too (run 52431126707)._ |
  | WebView2, in one test app | 20 of 20 looks true, and no wrong press | the check all the same, as other apps that hold one aren't measured |
  | Firefox | 80 of 80 looks true, and no wrong press, half of them covered as well, but only looked at shortly after the change. **But covered with the display on it can be old:** on Windows Server 2025 in 9 of the first 10 looks, 0.3 s after the change, with 4 wrong presses, and then in none of 10. On Windows 11 on ARM in none of 20. Why isn't known | the rule below. It isn't built yet: until then the build on main still goes on without a check |

  **Firefox's pages are refused in the first Windows release, unless their own PR is ready by then.** The release doesn't wait for it. Knowing why a page was old isn't the condition for that PR; one of these is:
  - Something is found that keeps a covered page of Firefox up to date, or by which Firefox tells that it is. Then it is worked in as any other while it is known to be up to date. If it isn't, or that can't be told, the second way holds.
  - Or it goes by the window, as "can't be told" isn't fresh here either:
    - **Wholly covered or minimised, or that can't be told:** nothing is read or done in its pages, and nobody is asked. The reason is "it can't be told whether the browser is drawing it". With the display on, the way on is "Begin with a `front` step to have it there."
    - **In sight, or partly, with the display on:** it goes on as today.
    - **With the display off:** _open until a page is also looked at 20 s and 60 s after the change. The PR waits for that too._

  Electron and WebView2 weren't tried with the window covered and the display off at once. An app built on Chromium in which the inner window isn't found is refused. None of this says anything of a locked PC.
- With the display off only 8 looks counted, since the page never caught up there.
- **What it costs:** an agent can't work in web pages once the display has gone off, so not overnight either. _Open, the owner's to decide: a setting, off at first, by which thirdhand keeps the display on while an agent works. Whether that holds, and whether it would turn on a display that is off, is to be measured._

**Windows' own screen on an unlocked PC**, such as its question for an administrator or what Ctrl+Alt+Del brings, isn't a lock, and "locked" would be untrue. The session says that it isn't locked, and the desktop that takes keys is another than the ordinary one. thirdhand does nothing but read then, also with the setting below, and asks nobody. The agent hears: "Windows is showing a screen of its own. This step can't be done until it is gone." If it comes between the question and the yes, the yes doesn't count and the question rests with `screen`, or is over if the client can't do that.

**A screen saver that asks for the password** is dealt with in the same way. The session says that it isn't locked, and the desktop that takes keys is "Screen-saver". The agent hears that it is running, that nothing is done until somebody has ended it, and that with one that asks for no password this would go on. The question rests with `saver`. A web page gives no content, as behind the lock, and the look says "A screen saver is running" where it would say that the PC is locked. If the session is locked too, what is said of the lock holds.

**Behind a screen saver without a password steps go on**, and with only the display off as well: anybody could use that PC, and people leave agents working while they are away. Such a screen saver runs on the desktop "Screen-saver" too, so the two are told apart by Windows' setting for the password (`SPI_GETSCREENSAVESECURE`), and by an employer's rule for it. Windows goes by such a rule and leaves it out of that setting: with the rule on and the person's own setting off it asked for the password and said that it wouldn't, on both systems (run 52485523561). Either one that is on counts, and so does one that can't be read. With the rule off and the person's own setting on, Windows asked for no password, and thirdhand does nothing there all the same: that is the safe side. A web page still gives no content there, since it may be old. **What needs a real key or the front is refused there**, since a key would go to the screen saver: the agent hears so, and that the person can turn the screen saver off.

**Measured on hosted machines, Windows Server 2025 and Windows 11 on ARM** (run 52483382099), at the session's flag, the desktop that takes keys and what thirdhand says, every 50 ms:

| | what thirdhand said | steps from behind, through thirdhand |
|---|---|---|
| locked | locked, at most 118 ms after it was. 2025: one lock, since nothing there unlocks it again. ARM: 20 | none done, each told as failed, with why |
| the session cut off, 20 times on each | locked, at most 272 ms after it was | the same |
| a screen saver with a password | closed, at most 44 ms after it began, and then at all 2,938 looks behind it. 2025: one round. ARM: 20 | the same |
| a screen saver without one, 20 times on each | open, at every one of 5,553 looks behind it | all 20 done on each, and told rightly |
| the display off, 20 times on each | open, at every look | all 20 done on each, and told rightly |

One look takes 1 ms in the middle. Around a lock and as the display goes off or on, single ones took up to 0.6 s. About once in each round, right before it was over, thirdhand said "open" while the other witness still said "locked", since that one looks only every 50 ms.

**Not measured:** signing in with a PIN or a face, another person signed in at the same time, Windows 11 on an Intel PC, and a rule of an employer's that locks a PC after a pause.

**What thirdhand says of a step there has to be true.** Behind the lock an app can do a step and report that it failed. So a step that was sent and isn't seen to have worked is told as "It isn't known whether this was done. Look first.", and never as failed. In a web page, and in a kind that wasn't measured, looking doesn't help while it is locked. There it says: "It isn't known whether this was done. Look once the PC is unlocked." The same holds if the computer was locked or unlocked while the step was being done: between the look and the press there is a moment that nothing can close.

**What doesn't stretch to a locked computer:** the level Full, a rule that allows, an "Always" from before, an "Allow for this job", and "Never ask me", whoever's it is. A step that only they let through is asked about.

**The question.**

- It says so first, in a line of its own: "Your PC is locked." (on a Mac, "Your Mac is locked."). Where it only counts as locked: "Your PC counts as locked: another account is in front, or it can't be told."
- It offers `once` alone, and is about the step, with its app or website. It is never about a place alone: PurePoint writes such a question itself, and doesn't show thirdhand's `message`.
- **In a chat the line is PurePoint's**, so it takes none of the 300 characters. It comes from `"locked": "locked"` or `"locked": "counts"` in the mark itself, `dev.purepoint/person-only`, beside `app`. It isn't a name of its own in `_meta`: a PurePoint that doesn't know one ignores it, and with "Never ask me" on says yes. A field in the mark that it doesn't know makes the question wrong, and nobody says yes.
- **PurePoint never answers such a one by itself**: not with "Never ask me" on, not if that is turned on while the question is open, and not with an answer from before.
- **A yes has to say that it knew**: `"dev.purepoint/locked": true` in its `_meta`, beside `answered-by`. The daemon beside thirdhand writes it only if the question had the line and the answer came from the person's press, in the chat there or on the other machine. Its own yes for "Never ask me" goes another way there. Without it the yes is none, since `answered-by` is the same for its "Never ask me".
- **Only a client gets it that names `dev.purepoint/locked-question`**, and is vouched for. The daemon on the computer whose apps they are names it, and is the only one that reads the mark.
- **A daemon on another machine, where the agent's chat is, never sees the mark.** It gets the question in PurePoint's own form, and an older one would leave out a field that it doesn't know, show the question without the line, and send back a yes. So that daemon says with each call whether it can show such a question, as it does for a plan. If it doesn't, the first daemon asks nobody and answers `cancel` with `"dev.purepoint/unanswered": "locked"`, and the question rests with `locked`, or is over if the client can't do that.
- **The daemon in whose chat the card stands writes the line into its text**, from the field, so an app or a phone that is older shows it too. The line doesn't count towards the 300 characters.
- **Such a question counts as asked, also with "Never ask me" on**: at most 16 in a call, and not the 1000 that the setting may answer.
- **On Windows it goes to the phones**, to a client that names `dev.purepoint/signed-question`. The line is the first of `words` in Q, so it is signed too. It needs no field of its own: thirdhand knows from having written it whether a question had it, as with `job`, and doesn't look for its words. An app's text that says the same only makes a question look stricter. The `message` around Q is then "An agent needs your leave. Answer on your phone."
- **Who can't get it:** the question rests with `locked` if the client can do that. If it can't, or no phone is connected on Windows, nothing is done, and the agent hears at once: "The computer is locked, so the person can't be asked. Nothing was done at that step."
- thirdhand's own window can't be answered then, so no question goes there and no minute runs. One that is open there when the computer locks rests in the same way, or is over if the client can't do that. If it is open on a phone too, it goes on there.

**The yes.** After it the window is read again and the step judged again, as part 3 says. Besides:

- **Locked since the question was asked:** that is something that changed, so the yes doesn't count. If the step can work behind the lock, the person is asked once more, with the line about it: whoever locks the PC and leaves has one more tap. If it can't, the question rests with `locked`, or is over if the client can't do that.
- **Unlocked since:** the yes counts, if all else is as it was, and if the step isn't in a web page, or a kind that wasn't measured, that may still be old. There it is used up, nothing is done, and the question rests with `old`, or is over if the client can't do that. It was given for the stricter case. The line about the lock is the only thing that may differ. The person may be back at the computer, so all that protects them there holds for this step as for any: their window, their cursor, the front.
- **What counts is how it is when the step is done.** Locked and unlocked again in between is unlocked, but for a page, and any kind that wasn't measured, the time after unlocking runs.
- **A yes is used up either way.** It never waits, neither for the computer to be unlocked nor for a page to be fresh.

**Refused, or at rest.** A step that can't work behind the lock is refused only if nobody was asked about it yet. Once the person has seen a question, it isn't lost by locking the computer:

| The question | The computer | What happens |
|---|---|---|
| not asked yet | locked, and the step can't work there | refused, and nobody is asked |
| not asked yet | locked, and the step works there | asked, with the line |
| open | locks | it stays open in the chat and on the phone. The yes is looked at as above, a no counts |
| at rest, then `again` | locked, and the step can't work there | `rests` with `locked` once more |
| at rest, then `again` | locked, and the step works there | the question, with the line. `changed` is only for what else is different |
| at rest, then `again` | locked, and the app, the window or the button isn't found | `rests` with `locked`, and not "gone", since it may only be out of reach. That would end the question for good |
| at rest, then `again` | locked, and a rule says "never" | "never" |
| at rest since it was locked, then `again` | unlocked | judged anew, as any other |

The 8 hours go on through all of it. No word goes out when the computer is unlocked: the card is there, and can be opened.

**The person has to be able to stop it from where they are.** At a locked computer they see nothing and have no key for it. So thirdhand does a step there only while the client that asked is connected, and a stop from the phone ends the call as the one at the computer does. If that isn't built or doesn't work on a system, thirdhand only reads there while it is locked. **The limit:** the client is PurePoint on the same computer, so its connection doesn't say that the phone still reaches it. Without a network nobody can stop a call that goes on by the setting below. That stands beside the setting.

**After unlocking, a note says what was done meanwhile:** each step in the words of its question, with the app and the time, the newest 50, and how many there were before. A step of which it isn't known whether it was done is there too, and says so. At first the note shows only how many, and the rest once it is pressed, since others may see the screen. It stays until the person closes it. It is only in thirdhand's memory, so it is gone if thirdhand ends before.

**One setting: "Agents may go on working while this PC is locked"** (on a Mac, "this Mac"). It is off at first.

- **On, all that doesn't stretch to a locked computer does**: the level, the rules and the earlier yeses count there as on an unlocked one. A "never", what can't work behind the lock, the lock screen and the stop stay as they are, and so does the note.
- The person turns it on by hand at the computer while it is unlocked. No phone, no agent and no client can. Off is possible from anywhere the person can answer, and counts from the next step on.
- **It stands right beside "Never ask me", as a second tick**, so that whoever turns that on to have work go on at night sees it then and not in the morning. _Open: what this tick says at first there. That is the owner's to decide._ Under it: "Without this, agents ask on your phone, or wait, as soon as the PC is locked." **A phone can turn on "Never ask me" in PurePoint, and this tick never goes with it**, whatever it says at first at the computer. If it is on already, the phone says so before: "Agents also go on while that Mac is locked."
- The first question about a locked computer says where it is: "You can let agents go on while it is locked, in thirdhand's settings on that PC."
- **On Windows** it is in thirdhand's settings, kept as "Never ask me" is in part 7: the value `while-locked`, which holds `1`. The note at each start says that it is on.
- **On Windows `while_locked` from a client counts for nothing**, as its "allow" does.
- **On a Mac** it is in PurePoint's Settings › Computer use. Only its app can turn it on, with its proof. PurePoint sends it in `dev.purepoint/caller` as `"while_locked": true`. It stands beside `layers` and in none of them, and anything but `true` refuses the call. It counts only from a client that is vouched for. A thirdhand that doesn't know it refuses the call, so PurePoint sends it only to one that does, and leaves it out while it is off.
  - **PurePoint writes it itself, from the setting of the Mac whose apps they are.** It isn't taken from an agent, a role, a project's file, a phone, or the machine that an agent on another one works on. PurePoint writes all of `dev.purepoint/caller` anew and drops one that came with the call.
  - Its daemon looks for itself whether the Mac is unlocked when it is turned on. If it can't tell, it isn't.
  - A call brings its rules once, at its start. So **when it is turned off, PurePoint cancels the calls that run with it**, as it does when the person lowers the level.
  - **The limit.** PurePoint keeps it where it keeps "Never ask me" and the level: in a file of the person's own that nobody else can read, but that any program of theirs can write. The daemon reads it as it starts. So an agent that isn't held to a role's commands can write the setting there and start the daemon anew, and no proof is asked for. That is so for "Never ask me" and the level today. Settings shows that it is on.

**What each release needs.** thirdhand 0.3.0 is for the Mac alone, and has to have "On a locked Mac" and the two rules in "Old pages on a Mac", with their rows. It doesn't wait for the sign. Nothing measured on Windows holds it up.

**The first Windows release has the reading form: while the computer is locked it does nothing but read**, and says at once "The computer is locked. Nothing is done until it is unlocked." A question that was asked before the lock is over, and a yes to it does nothing. Nobody is asked anything while it is locked, so what can't be read without a question isn't read. The setting "Agents may go on working while this PC is locked" isn't there. All else above that lets a step be done or asked about on a locked PC comes later. Without one of the two, "Never ask me" and Full would work behind the lock without anybody having said so.

**The settings say plainly:** "While this PC is locked nothing is done. For web pages its display has to be on as well." The release adds: "You can answer from anywhere while your PC is unlocked and awake." Beside it stands how to set that in Windows: no sleep, no screen saver, no display that goes off, and no lock after a pause. With it stands the price: "Whoever is at your PC can use it then." The names of these settings are taken from a real PC before the release. A lock by hand, by the lid, or by a rule of an employer's still ends it. The release says it only after the trial with a real iPhone, as under "What else the first Windows release waits for".

**These belong to both forms on Windows**, since they are about reading and about the time after the lock:

- a web page gives no content while it is locked, and the warning stands over any other kind that wasn't measured
- the time right after unlocking, with what ends it, its sentence and `old`
- Windows' own screen, and a screen saver with `saver`

So the reading form can't be built before the end of that time is measured either.

**What else the first Windows release waits for.** Only what does the wrong thing silently in ordinary use holds it up, as with the Mac's 0.3.0. Each has one line with where it is done. "No PR yet" means that nothing is built.

- **The person's phone signs the answer**, so that they can answer while they are away, as long as the PC is unlocked: the first version in part 7, and no more of that part. **The release says that the phone answers only after a trial with a real iPhone and a real PC** has shown it. No test shows Face ID, the Secure Enclave or the connecting. The iPhone's half is 2witstudios/PurePoint#854, and no iPhone build with it is uploaded before that trial either
- **A page that isn't drawn, or of which that isn't known, is refused**, also in an Electron app and in a WebView2 in another window: `pu/page-must-be-drawn`, which stands on #197
- **A page counts once it has been drawn for 3 s**: the same branch. If it was hidden, by whatever way, every old look and every wrong press counts, as long as its script is busy for less than 3 s. If they aren't enough, a page that came back from minimised is refused until the sign is there. What that costs is measured
- **A busy computer and an idle page: no old look and no wrong press**, in Chrome and Edge on both systems. The same branch
- **A page that was in sight all along and whose own script is busy: the Mac's rule**, as in "Steadily in sight" above. It is a known limit with its numbers, and holds up the release only if the page is still old 0.3 s after its script has let go. The release doesn't wait for the browser's sign
  - Whether the page's change was painted before the look began, or for a press before the press itself, is counted apart. The begin of the agent's call doesn't count for a press, since that can be 3 s earlier. The page itself writes down the frame after its change, by the same clock as the test, or a picture of the window shows it. If that isn't known, the change counts as painted. If it wasn't painted, the screen is as old as what is told. If it was, what is told is worse than what a person sees, and the known limit has to say so
- **Back to a page that the browser kept: no old look and no wrong press**, in a row of its own. That page was hidden, so nothing excuses one. It comes back in the same tab just as another goes, so its 3 s begin anew. In the row it changes as it is shown again, and then its script is busy for 0.5 and 2 s. Only rounds count in which the page says that it was kept: `pu/page-must-be-drawn`. Not measured yet
- **Pages covered by another window are measured**, at least 40 counted rounds for each browser and system, or they are refused: the same branch
- **A list that is open while a link's page comes** has no hosted row yet, only a test of the two readings: `a_page_that_no_window_took_is_remembered`. No PR yet
- **Firefox's pages are refused**, unless their own PR is ready by then. With it, a covered or minimised page is refused all the same, or kept up to date, its page is also right 20 s and 60 s after a change with the display off, nothing of another tab is told or pressed, and its first look tells no password field and no disabled button as an ordinary one. No PR yet
- **In a window for files no agent renames, makes or throws away anything**: by the text of a row's name, by F2, by a new folder or by `open` on the name's field: `pu/file-names-windows`, with #196. Shown in Windows' own windows for opening and for saving, on Server 2025 and on Windows 11 for ARM: 50 and 51 tries with nobody asked, and no file was changed in any (run 52484800798)
- **`open` on a row in a page's window for files is asked about before it is done**, since it hands a file over as the Open button does. The question says that it can't be told which file, and offers no "always". The engine does this already (`BLIND` in `crates/engine/tests/file_window.rs`). Shown in a real window on Windows Server 2025 and Windows 11 on ARM, with Chrome and Edge: after a no the page got and read nothing, and after a yes it got just that file (run 52513704416, 6 jobs on 0.3.1's branch at 95dbde39, Chrome also without administrator rights). The yes was the test program's, as for a question at the computer. Where Windows hides the file's ending, the question used to say "Search the web for “rowfile”". Now it says "Open “rowfile”, which can give a file (it can't be told which) to the website on …"
- **One click on such a row is asked about too**, since some systems open a file by the press that selects its row. In the same run, after a no the row wasn't selected, and after a yes it was. The window stayed open and the page got nothing either way
- **A file that is called like a refusing button is asked about like any other**: #200
- **A file on the clipboard goes into a page only by a yes for that paste**: #203, and `pu/pasted-files-windows` for the Windows hands
- **A field that gets the focus brings no window over the person's**: #202
- **Someone who presses Alt+Tab quickly while an agent works gets the window they chose.** On one ARM machine they didn't in 21 of 100 tries, with the build of `pu/choice-tab`. The same build had 0 of 100 on another ARM machine and 0 of 100 on Server 2025, and main 0 of 200 on two ARM machines and 0 of 100 on Server 2025 (run 52409680819, stopped before all its jobs were through). Main never ran on the machine where it went wrong, so whose doing it was isn't known. Closed by both side by side on the same ARM machines, or by a found cause. Leaf HAND-3.2
- **Keys that the person types while an agent's app is lent the front are told** to the agent, which is asked to tell the person, as on the Mac. thirdhand shows the person nothing itself. Telling is enough; it doesn't keep them out. 248 of 250 such keys went into the agent's app (run 52206143804), where a Return can press a button that nobody meant, and nobody was told. No PR yet
- **A page's own list of options is measured** in Chrome and Edge. It holds up the release only if a choice there does something unasked. Not measured yet
- **Quitting thirdhand first ends what is under way:** it finishes the step it is at, lets go of every key and mouse button, and gives the front back, within 3 s. Before #215 it ended at once: an app that was lent the front then stayed there in 33 of 50 tries on Server 2025 and in 49 of 50 on ARM, and what the person typed next would have gone into it. With #215 it was 0 of 50 on both. One hosted row quits it at many moments around a press with Shift, while the person drags and their mouse is held back for a menu, and while the front is lent. It is red if a key or a button stays held, if the front isn't back with the person's window, or if it takes longer than 3 s. The change is #215, and the row's numbers from before and after it are in that PR
- **Keys, counted once on the head that is released:** at least 99 of 100 arrive in a page for each browser and system, with x, Return, Ctrl+V, Escape and the arrows, and none of the person's are lost or astray meanwhile. At most 2 of 60 tries aimed at the moment of the key put it into the person's window, and the agent is told of each (`docs/guard.md`). No PR yet for the first

**What comes after it** are the known limits of the first Windows release. They stand in `docs/known-limits-windows.md` and nowhere else, and go out with it. **The first to be mended after the release:** thirdhand's window can be answered with the keyboard and with a screen reader (#59), and has a longer time for those who do. Until then no key answers it, and a question there ends after 60 s.

**To be measured before the part on a locked PC is built**, on Windows 11. What the Mac has to measure stands in its own part:

| | What depends on it |
|---|---|
| whether a value that an app changes behind the lock is read as it is now | the check after the yes. It is told for each kind of app by itself: one old look is enough, and no step is done in that kind while locked |
| the same and the steps in Win32 and WinUI, locked with the display off | whether any step is done on a locked PC once its display has gone off. Until then none is |
| whether what Windows says of the display, off or on, can be relied on behind the lock too | whether any step can be done on a locked PC at all |
| the same in Firefox, an Electron app, a WebView2 inside another window, WinForms and WPF | which kinds count as fresh |
| whether a page of Firefox is still true 20 s and 60 s after a change, with the display off too | whether it can be read with the display off. Firefox's PR waits for it |
| why a look had nothing of a page of Firefox that was in sight, in 1 of the first 10 looks on each system | nothing old was told, but nobody has looked into it |
| what keeps a covered or minimised page of Firefox up to date, or tells whether it is. If nothing does: what tells that its window is covered | which of the two ways Firefox's PR has. It waits for one of them |
| the first change in Chrome, Edge, an Electron app and a WebView2: a page in sight is read, and one that isn't drawn is refused | whether the first change can go in |
| whether the address and the content always come from the same page, also after the page went to another website behind the lock | whether a web page gives any content while locked. Until then it gives none |
| a sign from the browser that this very page is up to date, which no website can make, with a page whose script is busy, also in a frame of another website, and how long to wait for it | the second change, which comes after the first Windows release |
| a sign of freshness that no page can make | whether any step in a page is possible while locked |
| what tells thirdhand of each lock and unlocking, and of a screen saver that begins or ends, also if it lasts only a moment | whether the time after unlocking can be trusted, or starts anew after each gap |
| how long after unlocking, and after a screen saver, a page can still be old, with its window in sight and covered | the time that a page waits. Without it or a sign neither form can be built for Windows |
| whether a step that says it worked did, seen after unlocking | which kinds of control are refused beforehand, and where thirdhand has to say that it isn't known |
| what says that it is locked: by hand, after a pause, the lid, a cut remote session, another account in front | what counts as locked |
| whether a step that opens a dialog comes back, and whether that can be read and closed | whether such a step is refused beforehand |

**Tests.** Each has a planted fault that it has to notice. For Windows these are the later form's. The first Windows release has the rows about reading, about old pages, and about the time after unlocking, without resting. In place of the others it has these: each step while locked, by whatever leave, isn't done and nobody is asked; a question that is open as the PC locks is over; and a yes that comes then does nothing.

| What comes, with the computer locked | What has to happen |
|---|---|
| a step at Full, by an "allow", by an "Always", by an "Allow for this job", and with "Never ask me" on, each | asked about, with `once` alone |
| the same with the setting on | done, and in the note |
| a "never", with the setting on | refused |
| "Never ask me" in PurePoint, on before or turned on while the question is open | the person sees it, and nobody answers for them |
| "Never ask me" on, and 17 such questions in one call | the 17th gets `limit`, and the person sees 16 at most |
| a yes with `answered-by: person` and without `dev.purepoint/locked` | nothing is done |
| a daemon beside thirdhand that doesn't know `locked` in the mark, also with "Never ask me" on | no yes comes |
| an agent on another machine whose daemon doesn't say that it can show such a question | nobody is asked, and it rests with `locked` |
| "Never ask me" in thirdhand on Windows | the question goes to the phone |
| a client that doesn't name `dev.purepoint/locked-question` | nothing is asked and nothing done; it rests, or the agent hears why |
| a step that needs the front | refused, and nobody was asked |
| it locks between the question and the yes, for a step that works from behind | asked once more, with the line |
| the same for a step that needs the front, then `again` while it is locked, and once it isn't | `locked`, and the question |
| `again` while it is locked, and the window isn't found | `locked`, and not "gone" |
| a step in a page that changed behind the lock, at Full, with an "Always", with "Never ask me" and with the setting on, each | an error that names the lock and the old page; nobody was asked and nothing done |
| the same in a WebView2 inside another app's window, and in a kind that wasn't measured | the same |
| a page that changes its title or its clock all the time, locked | not taken as fresh |
| a page that went to a website with "never" behind the lock, while the address is still the old one | nothing of its content is told |
| a question about a page, then the lock, the page changes, and a yes | nothing is done, and it rests with `locked` |
| the same, and the yes comes right after unlocking, with the page still old | nothing is done, the yes is used up, and it rests with `old`. Without resting questions it is over, and the agent hears of the unlocking and not of a lock |
| a step in a page and a look at it right after unlocking, and both again once the time is over | the error that says "unlocked just now", and nothing read; then as at any time |
| thirdhand starts on an unlocked PC, and one that misses the unlocking | a page waits the time once, from the start or from when it can tell, and works then |
| a look while it is unlocked, then a lock and an unlocking with no look in between, then a step in a page | `old`, or the error if nobody was asked. The fault: it only looks before steps |
| the same with a screen saver | the same |
| the system tells nothing of locks, and a step in a page comes after a gap, then again once the time is over | the error, and then as at any time |
| a step in WinForms and in WPF right after unlocking, as long as they aren't measured | the error, with "this window" |
| a list of all windows while it is locked, with a browser among them | the browser is there, without the page's title |
| `again` right after unlocking, for a page | `old`, and the question once the time is over |
| it unlocks between the question and the yes, for a step that isn't in a page | done once |
| the same, and the button has another name now, or the person is typing in that window | not done, as at any time |
| an app does the step and reports that it failed | "It isn't known", and never "failed". "Look first" only where a look is true |
| it locks while a step is being done | "It isn't known", unless it was seen to have worked |
| it locks between two steps of one call | the second is asked about |
| the phone's `job` or `always` for such a question | no yes |
| a stop from the phone in the middle of a call | nothing more is done |
| `"while_locked": true` from a client that isn't vouched for | counts for nothing |
| the same in a layer, as `"true"` or `1`, or from an agent, a role or another machine | the call is refused, or it counts for nothing |
| the setting turned on from a phone, also along with "Never ask me", by an agent, and while it is locked | refused, and "Never ask me" alone is on |
| the setting turned off in the middle of a call | the next step isn't done |
| an app's text that says "Your PC is locked." in a question from before the lock, then the lock and a yes | the yes doesn't count |
| whether it is locked can't be told | as if locked |
| a press, a row, a tick and a value in Chrome and in Edge, and each in a kind that wasn't measured, with the setting on and off | refused, and nobody was asked |
| a step in Win32 and WinUI with the display off, as long as that isn't measured, and one where it can't be told whether it is off | refused, and nobody was asked |
| a look at Win32 and WinUI with the display off, as long as that isn't measured | it is read, and says at the top that the PC is locked and that this may be out of date |
| the display goes off between the question and the yes, on a locked PC | nothing is done, and it rests with `locked`, or is over if the client can't do that |
| a look at Chrome | that the window is there, and nothing of the page: no title, address or content |
| a look at a kind that wasn't measured and isn't a web page | it is read, and says at the top that the PC is locked, that this may be out of date, and that looking again doesn't help |
| two looks at Chrome that agree on an old value | not taken as fresh |
| on an unlocked PC, the display off, then a look and a step in a page that changed since, also with the window in sight | the error that the page isn't being drawn; nothing read or done, and nobody was asked |
| the window that keeps covered pages drawn doesn't come at all, then the same | the same |
| that window is missing once, and comes when it is shown anew | the page is read and worked in as at any time |
| a page in sight with the display on, in Chrome, Edge, an Electron app and a WebView2 | it is read and worked in as at any time. The fault: the inner window is looked for where it can't be found, and every page is refused |
| Firefox covered, and minimised, the page changes, then a look and a step by the old name, several times, at once and 60 s after the change | the error, and nothing pressed; or, if something keeps such a page up to date, nothing old told and no wrong button pressed. The same page in sight is read. The fault: Firefox goes on without a check |
| two windows of one browser, one drawn and one not, then a look and a step in the one that isn't | the error. The fault: any inner window of that browser that is shown is enough |
| Windows doesn't say whether it is shown, and an app built on Chromium where none is found | the error, with the reason that it can't be told, and not that the page isn't drawn |
| a second window that is minimised, a step in its page and one in another window of the app, with the display on and off. The other step is one that is judged by what stands around it, such as "Pay now", and not only one such as "Downloads" | the first is refused, and only with the display on is the agent sent to `front`. The other goes as it would without the minimised window. The fault: with the display off, the minimised window counts for the others too |
| the first look at a page that has only just come, with its window in sight and the display on | the page is read, and the agent doesn't hear that it isn't drawn |
| the page stops being drawn while it is read | nothing of it is told |
| the page is hidden between that look and the press, and could be shown again at once | nothing is pressed. The fault: it is drawn anew and then pressed |
| the display goes off between the question and the yes, for a step in a page, and `again` while it is off | nothing is done, and it rests with `undrawn`, or is over if the client can't do that |
| with the second change: the display goes on again, then a look and a step at once | nothing old is told, and no button pressed that has become another one |
| with the second change: a covered page that changes a button, then a look and a step at once, with its script idle, and busy for 0.5 s and 2 s as it is shown again | the same. The fault: a fixed wait in place of the browser's sign |
| with the second change: the page's script doesn't let go in time | the error that the page is busy; nothing read or done, and nobody was asked. After a yes, and after `again`, the question rests with `old` |
| with the second change: a page that changes its title and content all the time, and is busy as it is shown again | it counts as not fresh. The fault: a change in the page is taken as the sign |
| a screen saver that asks for the password on an unlocked PC, before a question and between it and the yes, also with the setting on | nothing is done, the question rests with `saver`, and the agent and the person read of the screen saver and not of a lock |
| Windows' question for an administrator on an unlocked PC, before a question and between it and the yes | nothing is done, and neither the agent nor the person reads "locked" |

## 5. Knowing that the client is PurePoint

Built on the Mac, in `crates/mac-app` (`introduce.rs`, `signature.rs`) and `app/mac/src/callers.rs`, and switched on since thirdhand 0.3.0: `SINCE` there is 0.22.1, and that PurePoint passed `.github/workflows/introduction.yml` as it was published (run 52541688791). A daemon that no such app has introduced isn't vouched for, and its questions go to thirdhand's window. Windows has no introductions: "On Windows" at the end of this part says how it is there. What follows is the plan it was built by. What is marked [tested] was tried on a hosted Mac with macOS 26.7.3 and PurePoint 0.21.0, as it is delivered ([run 52047872295](https://github.com/2witstudios/thirdhand/actions/runs/52047872295), branch `pu/mac-gate`).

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

The first two are PurePoint's to build, and thirdhand can't check the second from outside. So it takes introductions only from a version of the app that has both. Before `SINCE` names a version, the three ways are tried again with the real app, and each must be refused. `.github/workflows/introduction.yml` does that with a signed PurePoint, on macOS 26 and 27, since PurePoint's app needs 26.1: with the candidate, taken from the run that signed it, to find faults early, and then with the published one, which PurePoint builds anew. Only the second lets `SINCE` name it, and 0.22.1 passed (run 52541688791, macOS 26.7.3 and 27.0.1): the dmg with the SHA-256 `beb51c09052b5de1da81461ce258a1f368a0eef643f350c95586cee822ed7b11`, the app with the CDHash `782c8109b2d0525fc935053a454500f8c1c5b82e`, and its `pu-engine` with `acac7f4ad4a90c6742ab7676d46cc1bc409bd3a6`. Its candidate had passed before (run 52526136955): `dcbf627a1626263d9a50991a61a5738800c477dedcf5ae09816b9d3b4d0e985e`, `3e1fe0b5672e3a437ee6603660eaa5703a635998` and `acac7f4ad4a90c6742ab7676d46cc1bc409bd3a6`. `app/mac/tests/attacks.py` on `main` wants an ordinary start vouched for first, since a refusal says nothing otherwise. Each way then has to show that it was tried: that what the agent did reached the app, that the listener heard, and that the same listener vouches for the app's own daemon right after. The same goes over a listener whose check is taken out, and there each of them has to get through. Where the app itself doesn't introduce the agent's daemon, only the agent's own word can get through there: if PurePoint introduced a real daemon that isn't its own, thirdhand couldn't tell.

A fourth way is a library of the agent's inside the real app, loaded by `DYLD_INSERT_LIBRARIES`. The app's signature stays right, so nothing above would find it. macOS keeps such a library out of a program with the hardened runtime, and thirdhand refuses an app or a daemon without that, or with an entitlement that lets others inside. But macOS does so only while System Integrity Protection is on. With it on, a small program with the hardened runtime ignored the library, and with it off, on GitHub's Macs, the same program and PurePoint 0.22.0 loaded it [tested]. So `attacks.py` reads PurePoint's signature for this, and puts a library into the app: with the protection off it has to get in, which shows that the case works, and that is counted by itself, never as refused. So that PurePoint keeps it out with the protection on can't be tried there. With it on, the published `pu-engine` was tried by hand, on macOS 27.2.1 (26B131): that of 0.22.0 and that of 0.22.1 each kept the library out, 3 of 3 times, and a program without the hardened runtime loaded the same one [tested]. For PurePoint's app itself it isn't tried [guess, from its signature]. **On a Mac whose owner switched the protection off, this way is open.**

### After a restart

thirdhand keeps who was introduced in its memory alone, so a restart of thirdhand forgets it, and a restart of PurePoint brings a new daemon. **PurePoint's app sees to both** (its `DaemonIntroduction.swift`): it introduces the daemon as soon as it has started it, keeps the XPC connection, and introduces it again when that ends: after 1 s, and then with longer pauses, 60 s at most, for as long as nothing answers. So a thirdhand that was away for long can be back for up to a minute without an introduction, and asks in its own window meanwhile. launchd starts thirdhand for the message if it doesn't run. An answer always comes, `vouched` or why not, also from a copy that vouches for nobody. `app/mac/tests/try.sh` tries that against the real launchd.

Whether a caller is vouched for is asked for each call and not once for the connection, so an introduction that comes after the daemon has connected counts from the next call on. Its first call can still be here before the introduction. So a process that passes as `pu-engine`, and isn't introduced yet, is waited for once, for 5 s at most. Before that nothing is done, since its agent's rules only count once it is vouched for. A stop, or the end of the call, ends the wait. When the time is up the question goes to the window, and the client hears why (part 1). Nobody else is waited for.

One thing no introduction closes. On a Mac the delivered daemon takes answers at the computer only from PurePoint's app, which proves itself. But a phone may answer too, and PurePoint's contract says that an agent with a full shell can confirm one of its own, through `launchctl` or `ssh localhost`. That phone then answers the real daemon.

### On Windows

PurePoint's programs and thirdhand's aren't signed by anybody there, so no signature says which program it is. thirdhand goes by what Windows says of the live process that joined, and by the person's own yes. **PurePoint's daemon joins thirdhand itself, as on the Mac.** What comes through `thirdhand mcp` is never vouched for, and nobody guesses who started it. It is built in `app/windows/src/callers.rs`.

**The pipe.** Both sides are built against this.

1. Its name is `\\.\pipe\thirdhand-<SID>`, with the SID of the account as text and nothing after it. Only the installed program serves it: `<profile>\AppData\Local\Programs\thirdhand\thirdhand.exe`. The profile comes from the account (`GetUserProfileDirectoryW` on the process' own token), never from the environment. Windows' known folders follow `USERPROFILE`, also when they are given the token [tested on Windows 11, 26300]. Whether a program is the one that is installed goes by the path of its process. Upper and lower case are the same. thirdhand knows a program by its short name (`PROGRA~1`) too. It follows links in its own path and in the profile's, and Windows does so in the path of a process. PurePoint follows them only as far as the profile's `AppData\Local`: `Programs\thirdhand\thirdhand.exe` has to lie there itself, since an agent could put a link in its place. A copy that lies elsewhere has a longer name that nobody else needs to know.
2. This account alone may open it: it is the owner, and the only one in the list of those who may. Nobody from another computer can.
3. Whoever joins opens it with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`, so that whatever serves it can't act in their name.
4. **PurePoint checks who serves it before the first byte.** The pipe's owner is this account. `GetNamedPipeServerProcessId` gives a number, and PurePoint opens that process and holds it. `QueryFullProcessImageNameW` on it gives exactly the path above, as a whole and whatever the case. The process still runs, and the pipe gives the same number again. If anything is unclear nothing is sent. So nobody gets anything by taking the name first.
   **Every account on the PC can take it.** Then thirdhand doesn't run: it falls back to no other name, and whoever wants it hears that something else has the name of its pipe. `status` ends with 1 then.
5. Then come the same lines as on the Mac: `{"thirdhand":1,"want":"mcp"}`, the answer, and MCP.
6. If there is no such pipe, PurePoint runs that same program with `status`, outside any job that ends what is in it and with its output to `NUL`, waits for that process alone, and joins again. `status` starts the process that stays if there is none, and its exit code 0 means that the pipe is there. From then on the name is never free while that process runs: the next instance is there before a connection is handed on. If there is still none after that, PurePoint's call fails: whether it has an older thirdhand before it is told by the file, below. That takes 5 seconds at most, and 20 more if an older thirdhand has to end first. So PurePoint allows it at least 30.

**From 0.3.3 on `thirdhand.exe` says its version in its file's `VERSIONINFO`.** Up to 0.3.2 it had none. So the file alone decides, before PurePoint looks for the pipe: one that Windows could read and that says no version is started with `thirdhand mcp`, and any other is only ever joined. The installer gives the new file its name once it is whole. The release reads it back from both finished archives.

**A thirdhand that runs as administrator** isn't measured. If PurePoint can't open its process, nothing is sent.

**`quit`, an update, and the names from before.** Up to 0.3.2 every copy called its pipe `\\.\pipe\thirdhand-<SID>-<16 hex digits of a hash of its path>`. The installed program serves that name of its own path besides the new one, for agents that began before an update. Nobody is vouched for who comes by that name.

- `thirdhand quit` ends the process that serves the new name, and an older one that has only the old name. Steps under way end first. Then both names are gone.
- As it starts, thirdhand takes the new name, ends an older one that still has the old name, and then takes that too. If that one doesn't end in 20 seconds, it is tried again and again. So the installer starts the new one as soon as it lies there: an older one that was only just starting then finds the name taken, and ends by itself.
- While it is updated there is no pipe for a moment. A connection that was open closes, and what was being done is told as unknown. A process that still ends runs a file with another name by then (`thirdhand.exe.<id>.old`), so PurePoint's check fails. It tries again for 10 seconds, and then the call fails.

**Its version counts.** The first PurePoint that is trusted has to join like this, and has to take whatever only the person can say from its app alone, or from a phone or machine that the person confirmed. Before that, any program that it couldn't trace to an agent passed for the person there. Older ones never join. They start `thirdhand mcp`, and are asked about in thirdhand's window. `SINCE` in `app/windows/src/callers.rs` names the first that is trusted. It is set last, to a published version that was tried with thirdhand. Until then none is trusted.

PurePoint keeps to this: **every Windows build that isn't a release is marked** with `VS_FF_PRERELEASE` in that file's `VERSIONINFO`, and none carries a release's number. thirdhand refuses a marked one whatever its number, a number below `SINCE`, and a file that says none or can't be read. A trial build without the mark is made inside a hosted job and kept nowhere. A PurePoint that can't find its account's folder or its app takes nobody for the person: a test there holds that, and it has to stay.

**thirdhand vouches for it only if all of these hold:**

1. **It is the installed PurePoint**: the process runs `<profile>\AppData\Local\PurePoint\pu-engine.exe`, or the copy that `pu` starts, `<profile>\.pu\bin\pu-engine.exe`. Each is compared as a whole path. One that an update has renamed (`pu-engine.exe.old-…`) isn't one of them any more, and the reason says to restart PurePoint.
2. **It serves the person's own PurePoint**: it is the process that `GetNamedPipeServerProcessId` names for the pipe of `<profile>\.pu\daemon.sock`. An agent can run the same program with a home of its own, and that one serves another pipe.
3. **Its version is `SINCE` or later**, as the fixed part of its file's `VERSIONINFO` says (`dwFileVersionMS` and the upper half of `dwFileVersionLS`). It is read from the file that the process runs, and counts only if the process still runs under that name afterwards.
4. **The person said yes once**, in thirdhand's own window.

thirdhand opens the process as soon as it has joined, and holds it as long as the connection lasts, so its number can't come to mean another. One that began only after it joined isn't it. The first three are looked at once for each connection. If Windows can't say, that is no yes, and it is looked at again with the next call. Whether the process still runs, and whether the yes still holds, is asked for each call.

**The yes.** The window says: "Let PurePoint answer for you from now on? What PurePoint says you allowed counts, with its level, its rules, its “Never ask me” and your phones."

- It comes when a PurePoint that passes the first three first calls a tool. The call waits, and nothing is done before. All that come meanwhile wait for the same answer. The client hears that it is asked for.
- Only a real click in that window gives it. "Never ask me" doesn't, a phone doesn't, nothing in a chat does, and on a locked PC nobody is asked.
- A no holds until thirdhand ends. No answer isn't a no: the questions then come in thirdhand's window, and it isn't asked again for that connection.
- It is kept for this account and the PurePoint that is installed in that place (`HKEY_CURRENT_USER\Software\thirdhand`), so it outlives a restart and an update of either program.
- **It can be taken back in thirdhand's settings, and that counts at once**, in this order:
  1. From that moment nothing of PurePoint's counts as the person's: no level, no rule that allows, no answer. Its rules can still make it stricter, as any program's can.
  2. Every call that runs ends before its next step, whoever's it is. The agent hears what was done and what wasn't: "Stopped by the person while this ran. They let agents go on since, but not with this." Agents aren't stopped by it.
  3. An answer to a question that was open in the chat doesn't count, and nothing is done for it.
  4. All that was allowed for a job is gone.
  5. The yes is taken out of the registry. If Windows doesn't let that happen, the settings say that it would count again after a restart.

  Two seconds later thirdhand closes PurePoint's connections. By then a call that ran has mostly said how far it came. PurePoint takes back the cards that are open as a connection closes. It may join again at once: its next call is a stranger's, and the reason is the one for a no.

**What the client hears when it isn't vouched for.** Its questions then come in thirdhand's window, and the news of that (part 1) ends with one of these. Only the first is said to a program that doesn't look like PurePoint.

| When | The reason |
|---|---|
| it is neither of the two programs above, or it came through `thirdhand mcp`, as an older PurePoint does | thirdhand can't tell that this program speaks for you |
| it has the name `pu-engine.exe` and serves the person's PurePoint, but lies in another folder | this PurePoint isn't in the folder that its installer suggests. Install it there, then it can ask you in its chat |
| it was renamed by an update | PurePoint was updated, and the one from before still runs. Restart PurePoint, then it can ask you in its chat |
| its version is below `SINCE`, it says none, or it is marked as no release | this PurePoint is too old to ask you in its chat on Windows. PurePoint *a.b.c* can |
| `SINCE` names none yet | no version of PurePoint for Windows is trusted with your answers yet |
| another process serves the person's PurePoint | this PurePoint isn't the one of your own account's folder |
| nobody serves the person's PurePoint, as when `HOME` is set for good | this PurePoint doesn't run from your own account's folder. That can be because HOME is set on this PC |
| it began only after it joined, by the clock: the clock was set back | this PC's clock was set back since PurePoint started. Restart PurePoint, then it can ask you in its chat |
| its pipe is busy, or Windows doesn't say | Windows doesn't say just now whether this is your own PurePoint |
| the person hasn't said yes: while they are asked, and if they didn't answer | PurePoint may ask you in its chat only once you have allowed that in thirdhand's own window |
| they said no, or took it back | you didn't let PurePoint ask you in its chat. thirdhand's settings can change that |

After a yes it is as on the Mac: the questions come in the chat with every answer it has there, and PurePoint's level and rules hold. For everybody else nothing changes.

**The limit** is that of part 6. A program with the person's own rights could write that yes into the registry, or put its own program in the place of PurePoint's. It could then also do the thing itself. An agent that only uses its tools gets no yes that way.

As on the Mac, one thing stays open: a phone that PurePoint confirmed can answer too, and an agent with a shell may be able to confirm one of its own.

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

Being built. The signature, and a question that stands at the phones and in the window at once, are in the code and tested with a phone that isn't real. What is missing is a way to connect a phone, so nobody is asked like this yet.

**It comes in steps.** What is marked **[later]** below isn't in the first version. Nobody builds it or tests against it before its turn, and until then what stands under "First" holds instead.

| | First | Later, in this order |
|---|---|---|
| A yes for more than one step | `offers` is always `["once"]`. The window on the PC has no button for it either, and neither says anything of such a yes. The phone knows `job` from the start, so it needs no new app for it | 1. `job` from a phone |
| "Never ask me" | by hand in thirdhand's settings on the PC, until thirdhand ends | 2. signed by a phone, 12 hours at most |
| After thirdhand has ended | the phones are forgotten and are connected again at the PC. `connect` always says `"kept": false`, and there is no tick | 3. the list in the registry |
| A question that nobody answers | is over after its 600 seconds, and `ended` says `time` | 4. it rests, as in part 4 |
| Another question is open | the new one is refused at once | 4. it rests from the beginning |
| A locked PC | thirdhand only reads (part 4, "What each release needs") | 5. full work on a locked PC |

This is for a PurePoint that isn't vouched for on Windows: one that is too old, or that the person didn't let answer for them (part 5, "On Windows"). Its word that the person answered isn't enough. Instead thirdhand writes the question, the phone signs the answer, and thirdhand checks that. PurePoint only carries both. It can hold them back, and it can't make a yes. One that is vouched for is asked in its chat, and its phones answer there as on the Mac.

**What it doesn't protect from** is what part 6 says of the window: a program with the person's own rights can change thirdhand's memory, start a changed copy of it, or do the thing itself. The signature is against a PurePoint that was deceived or exchanged, and against false messages.

"base64url" is without `=` at the end. Names in `code` are matched letter by letter. In what thirdhand gets, a field that isn't known, one that is missing and a key that stands twice each make the whole message wrong. `_meta` is everybody's: what else stands in it means nothing.

### The question

thirdhand writes it once, as JSON in UTF-8 of at most 16,384 bytes. These bytes are **Q**. They travel in base64url, and nobody writes them anew on the way.

| Field | What it is |
|---|---|
| `v` | `1` |
| `id` | 32 bytes from the system's random numbers, in base64url. New for each question |
| `computer` | the PC's name, at most 60 characters |
| `heading`, `words` | what thirdhand's own window says, `words` line by line. For now both say the same. **[later]** Without what is said of an answer that Q doesn't offer |
| `offers` | `["once"]`. **[later]** `["once","job"]` too |
| `seconds` | how long it is open, 600 at most |
| `ends` | when that is, in seconds since 1970. Only for showing |

These lines of `words` are always so:

- Who asks is known to nobody here: "The program that asks says it is for: Release notes".
- **[later]** **In the window on Windows the button for a whole job is "Allow for up to 12 hours"**, with the line about it that the next point has. It comes after the first release (#54). Until then nothing in the window or in Q speaks of a yes that holds longer.
- **[later]** **`job` is offered only if a line says what it allows, for whom and how long**. thirdhand knows that from having written the line, and doesn't look for its words, which an app's text can hold too: "“Allow for up to 12 hours” is for this button, also with other things filled in, and for everything that asks through the same connection. It ends sooner when that closes." For an app or a website it begins with "is for using this app" or "this website".
- The last is how many phones can answer: "2 phones can answer on this PC." Nobody can take that out on the way, so the person hears of a phone too many wherever they are.

**On the way out** Q is in an `elicitation/create` as in part 1, with `"_meta": {"dev.thirdhand/question": "<Q>", "dev.thirdhand/keys": ["<key ID>", …]}`. The keys are those of the connected phones. Its `message` is always "An agent needs your leave. Answer on your phone, or in thirdhand's window on the PC." thirdhand sends it only while a phone is connected, and only to a client that names the extension `dev.purepoint/signed-question`. Everyone else gets the window alone, for its minute.

**The phone** copies Q once. It shows that copy and signs for that copy, and reads nothing again in between. Another Q, also from another PC, waits its turn and never takes the place of the one that is shown. Only the end of this one closes the view, and a signature that was just made is then thrown away.

- It shows `computer`, `heading` and all of `words`, as plain characters: no links and no formatting, and marks for what nobody sees, as in PurePoint's `exactly`. It cuts nothing. If a field isn't as above, it shows no question.
- What PurePoint says itself, such as the agent's or the machine's name, stands apart from that, under "PurePoint says".
- A yes can be pressed only once the end has been in view. The buttons are "Allow once" and "Don't allow", and "Allow for up to 12 hours" only if `offers` has `job`.
- The notification and the prompt of Face ID have fixed words, with nothing in them from the PC. The notification only opens the app, which then fetches Q. If it is over by then, the app says "This question has ended."

**In the PC's chat** the card has no answer to give. It says where to answer, and can ask thirdhand to raise its window.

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

The key is made for this alone, not the one the phone has for PurePoint's mesh. It is in the Secure Enclave, only on this device, only while the phone has a passcode, and can be used only while the phone is unlocked (`kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly`, with `privateKeyUsage` and `userPresence`). Each signature needs Face ID, Touch ID or the passcode anew: an `LAContext` of its own, and none that is used again.

### What a yes from the phone is for

What part 3 says holds: one question, once, and the step is judged again. Besides:

- **[later]** **`job` is this connection**, 12 hours at most, as in part 2. thirdhand notes which key gave it. **Taking that phone off ends every yes it gave, at once**, also in a call that is running.
- There is no `always`, and no rule comes from an answer.
- **What the client says of its agent only makes things stricter.** `dev.purepoint/caller` is read, and if it can't be, nothing is done. Its "never" and "ask" count, and so does a level below this PC's own. Its "allow" and a higher level don't. A client that leaves it out is asked about as any program.
- **It can't** connect a phone, end the person's stop, change the version, or turn on "Never ask me". That takes thirdhand's window. **[later]** "Never ask me" can be turned on with a signature of its own, [below](#later-a-phone-turns-on-never-ask-me), and never by an answer to a question.

### The end of a question

The window shows the same question and stays as long as the phone's. **The first answer that counts ends it in both places**, and so do the 600 seconds by the clock that nobody can set, a stop, a cancelled call, a client that is gone, and thirdhand's own end. Taking a phone off ends its part. After that nothing counts: thirdhand forgets `id` before it does the step.

- **thirdhand says the end** with the notification `notifications/dev.thirdhand/ended`, `{"id": "<id>", "how": "<word>"}`: `phone`, `window`, `time`, `stopped` or `locked`. After the 600 seconds it is `time`. `locked` is for a question that was open as the PC was locked. `phone` comes as the phone's right yes or its no is taken, before the step, and not after a wrong answer or a plain `cancel`. **It means answered at the phone, and no more: neither allowed nor done.** The step can still be refused, as after a lock or because something changed, and the person may be asked once more, with a new `id`. So PurePoint may count the step's time from it, and tells nobody that the step was done. A no in the window still counts if it comes as `phone` is being told. An `ended` that comes after the call's result, as it can to a client that reads slowly, changes nothing, and PurePoint ignores it. What Windows tells of each lock is still to be measured (part 4). So thirdhand also looks by itself, once a second while a question is open, and always right before the step. A lock that is shorter than that and that Windows didn't tell of can go unnoticed. **[later]** To a client that also names `dev.purepoint/resting-question` it is `rests` then. After that the card stays, and the phone forgets Q. After the others PurePoint takes the card away, and phones say "Answered on the PC", that the time was up, that it was stopped, or "Your PC was locked, so this can't be done now."
- **After `window`** PurePoint sends the call again at once, with `{"action": "cancel", "_meta": {"dev.thirdhand/ended": "<id>"}}`, if it has no request out for this question. It has one out if the phone's answer was just on its way, or if a wrong one came before.
- **After `time`, `stopped` or `locked`** it sends the same, if it has no request out, and gets the call's result.
  - **It comes with the newest `requestState` that PurePoint has for this question.** One with an older is refused and changes nothing.
  - **That result is only words**, with the receipts of the steps before the question. No step is ever done by it, so the 10 seconds below don't hold for it. thirdhand keeps it until the connection ends or its place is needed for another call. If a request is out as the question ends, that one gets the result, and there is no second.
  - **Refused means a JSON-RPC error** with `"dev.thirdhand/refused": true` in its `data`, here and wherever this part says it of a message, and never a result. As long as the question is open, PurePoint gives it to nobody as the end of the call.
  - **After one of these three words the call is over for PurePoint, whatever comes back.** If no result comes, because of an error, a refusal or a connection that is gone, the agent hears from PurePoint: for `time` "The person was asked and didn't answer in time.", for `stopped` "Stopped by the person.", for `locked` "The computer was locked before the person answered." After each comes: "Nothing was done at that step. The steps before it may have been done, so look first."
  - **If the connection is gone and none of the three words came:** with no request out since the question, nothing was done at that step, and the agent hears "thirdhand ended while its question waited." and the same two sentences. With one out, it isn't known whether the step was done, and the agent hears that.
- **If a request for this question is waiting, or one comes with its `requestState` within 10 seconds, it gets what came of the window's answer**, and a yes there is done then. Not so with a plain `cancel`, one with another `id`, or a no: then nothing is done. Nor if none comes in the 10 seconds.
- **At any other time a plain `cancel` ends the question**, and nothing is done. One with `dev.thirdhand/ended` that doesn't fit changes nothing, and neither does one with `dev.thirdhand/again`, which the first version doesn't know.
- **Whoever stops the agent while its question is open** has PurePoint send `notifications/cancelled` with the ID of the request that is out for it, or else of the one that brought the question, though that has had its answer. Either ends the call as long as the question is open. Without it the window would stand there for nothing. **[later]** Once it rests, part 4 says which request is named.
- **A yes in the window before the 600 seconds end keeps its 10 seconds**, also beyond them. If nothing comes in these, nothing is done, and the question is over. If the PC is locked in them, that yes doesn't count any more, also if it is unlocked again before the request comes. The result says that the computer was locked.
- An answer that is wrong is none. The question goes on in the window, the phone isn't asked again, and the request that brought it waits.
- **After a no, and after no answer in the 600 seconds, the same question from the same connection gets the same answer for 10 minutes**. The agent hears until when, and each time it asks again, that the person wasn't asked this time and an earlier answer holds. Otherwise an agent could ask somebody who sleeps every 10 minutes. A question that ended in another way, as by the lock, a stop or a cancelled call, doesn't count for this. Nor does one that went to the window alone and had no answer there: nothing changes for those. **[later]** After no answer it rests, as in part 4.
- **Another question is open.** One question is open at a time, on the PC and on its phones. One that comes meanwhile is refused at once, and nobody is asked. The agent hears: "Another question to the person is open, so this step couldn't be asked about. It wasn't done. Try again once that one is over. It can take 10 minutes or more."
  - **The place is held until the step is done or refused**: through the 10 seconds after a yes in the window, and while the person is asked once more because something changed (part 3). So nobody else's question comes in between. Later steps of the call don't hold it.
  - It is neither a no nor "no answer": the 10 minutes above don't begin with it, and PurePoint doesn't count it among the 16 of a call.
  - Steps before it in the same call stay done, and the agent gets their receipts.
  - It says nothing of the other question: no app, no agent, no words.
  - It holds both ways, if one of the two goes to a phone: also for a question to the window alone, and for one to a phone while the window has a question of its own. Two for the window alone take turns, as part 1 says, and one that waits its turn there counts as open too. So one for a phone is refused until all of them are over.
  - **[later]** To a client that can rest, it rests from the beginning.
- **The limit:** a program that asks and asks can keep the PC's one question busy. And a question is the same only if all it says is the same: a window's title that counts, such as "Inbox (3)", makes a new one, so somebody who sleeps can be asked again within the 10 minutes.

### thirdhand's settings on the PC

Today thirdhand has no window on Windows but the question. This needs one more: **thirdhand's settings**, from its entry in the Start menu and its icon beside the clock. It lists the phones that can answer, each with its name, its code and how long it has been connected, and with **Take off**. It has **Connect a phone**, "Never ask me", and the stop, and says what a locked PC means (part 4). It also says that phones and "Never ask me" last until thirdhand ends. Any program can open it. What gives a right in it is pressed only by part 6's rules. Taking a phone off, turning "Never ask me" off and stopping only take away. **[later]** Those may be pressed with keys too.

**In the first version** the settings are the question's own window with more buttons, so all of part 6 holds there, and no key and no screen reader works it yet (#59). They open from the icon beside the clock and with `thirdhand settings`. Windows puts a new icon behind the arrow there, among the hidden ones, until the person drags it out, so PurePoint's Settings › Computer use names the command; the entry in the Start menu comes with an installer. **A question goes first**: the settings close as one comes, and are there again after it. So an agent that asks again and again can keep them from standing long enough to be pressed; the stop key works all the while. That is Ctrl+Alt+Escape, or Ctrl+Alt+Shift+Escape if another app has it as thirdhand starts. Then `thirdhand status`, the settings and each agent's next answer say so, and if both are taken they name the icon. That holds until thirdhand starts again. **Whatever changes meanwhile is there at once**: a phone that was connected or taken off, and the stop. The newest phones stand first, three at a time, so that the window fits on a small screen. Any program can take the icon away; `thirdhand settings` brings it back. "Quit thirdhand" ends it as `thirdhand quit` does. The level for programs that nobody vouches for isn't here: it is Ask.

### Connecting a phone

It begins at the PC, so nobody can bring this window up unasked:

1. The person presses **Connect a phone** in the settings. For 5 minutes thirdhand takes one key. Without that it takes none. **At most 16 phones are connected to one PC.** With 16 the button takes no key and says: "16 phones are connected. Take one off first." **[later]** A kept list with more doesn't count, as a damaged one doesn't.
2. On the phone they choose the PC. The phone makes a **new key for each try** and shows its **code**: the first 10 bytes of SHA-256 over `dev.thirdhand/connect/1`, `00` and the key, in base32 (RFC 4648), as four groups of four.
3. PurePoint calls `dev.thirdhand/connect` with `{"key": "<the 65 bytes in base64url>", "name": "<at most 40 characters>"}`.
4. thirdhand reckons the code from the key it got. For each group its window shows three, in a random order: the right one and two drawn at random. The person presses the one that stands on their phone, and above it is said that this phone will then be able to say yes for them. **"None of these"** is always there. Whether a group was right is said only after the fourth. The name is shown as what the phone calls itself.
5. **One wrong, or "None of these", ends it**: "This isn't your phone's code. Something on the way may have exchanged it. Nothing was connected." A new try begins at 1.
6. **The phone keeps the keys it had until this PC no longer lists them**, so a try that fails takes nothing away. A phone that connects once more counts twice. So if one of the same name is there already, thirdhand asks whether to take the older one off. It asks before it answers, and the older one goes only once the new one is connected.

Whoever presses blindly gets through once in 81 times. An exchanged key has another code, so the person who looks finds none of theirs.

`connect` answers when that is over, after 5 minutes at the most. **[later]** If Windows' question is still open then, it is `"kept": false`, and the settings show it if the phone is kept after all:

| Answer | |
|---|---|
| `{"connected": true, "kept": true}` | **[later]** also after a restart |
| `{"connected": true, "kept": false}` | until thirdhand ends |
| `{"connected": false, "why": "not-open"}` | nobody pressed **Connect a phone**. The phone says to do that first |
| `"why": "refused"` | a wrong group, "None of these", or closed |
| `"why": "busy"` | a key is being looked at already |
| `"why": "time"` | the 5 minutes are over |
| `"why": "locked"` | the PC was locked meanwhile. The person presses **Connect a phone** again |
| `"why": "wrong"` | the key is no point of P-256, or the message is wrong |

All of it comes through PurePoint, which can say "connected" though it isn't so. The settings on the PC are what holds.

**`dev.thirdhand/phones`** asks for the key IDs of all that are connected, and **[later]** `notifications/dev.thirdhand/phones` tells them whenever one is added or taken off. A phone that isn't among them any more says "This PC doesn't know your phone any more. Connect it again." One that hears of another says so. That helps only if PurePoint passes it on; the line in Q doesn't need it. `thirdhand status` lists them too.

PurePoint's own list of confirmed phones counts for nothing here: an agent can get one onto it. PurePoint says so where it shows that list, with one button that leads to connecting.

### After a restart

**First:** thirdhand forgets the phones and "Never ask me" when it ends. That is the one program that stays, with the icon beside the clock. What PurePoint starts for each chat (`thirdhand mcp`) only passes messages on to it. When one of those ends, its connection and its yes for a job end, and nothing else. Neither the phones nor "Never ask me" is written to the disk or the registry, and nothing is read from there. That is safe, but after a restart of Windows, an update or a crash nobody can answer from away until they have been at the PC. A phone that asks for `dev.thirdhand/phones` then hears that it isn't known any more.

**[later]** All the rest under this heading.

thirdhand forgets the phones when it ends, unless the person ticks **"Keep it after a restart"** as they connect one. It isn't ticked before, and below it stands the price: "A program that gets administrator's rights on this PC could then add a phone of its own."

**The list is kept where only an administrator can write**, and Windows itself asks before it is written. A file of the person's own won't do, since each of their programs can change it. These don't help either:

- **The TPM** keeps a key from being copied, and lets any program of the person's use it.
- **A list that the phone has signed** shows a change, and not an exchange: a program can put its own list there, signed by its own phone, and after a restart thirdhand knows of no other.

How:

- The place is `HKEY_LOCAL_MACHINE\SOFTWARE\thirdhand\<the person's SID>`, one value for each phone. The SID is the one thirdhand reads of its own process, as `reg.exe` can run as another account. It is written by Windows' own `reg.exe`, by its full path from `GetSystemDirectoryW`, started with `runas`. thirdhand itself never runs as administrator: its folder is the person's to write, and whatever lay there would get those rights too.
- **Nothing that came from elsewhere stands in that line as text.** The value is named `phone-` and the 64 hex digits of the key's SHA-256, and holds one word in base64url: the JSON `{"v":1,"key":…,"name":…,"since":…}`. "Never ask me" is the value `never-ask`, which holds `1`. So all that changes in the line is made of letters, digits, `-` and `_`, and anything else isn't started.
- thirdhand takes the list, at its start and right after it was written, only if that key and `SOFTWARE\thirdhand` both belong to Administrators (`S-1-5-32-544`), SYSTEM (`S-1-5-18`) or TrustedInstaller, and nobody else may write there. Writing is setting a value, making a key or a link below it, `DELETE`, `WRITE_DAC`, `WRITE_OWNER`, and the general rights that hold one of these. CREATOR OWNER (`S-1-3-0`) may stand there only for what is made below. If any of it is otherwise or can't be read, no phone is connected by it, and `status` says why.
- **At each start with a list that counts, thirdhand shows a note on the screen**: how many phones can answer, each with its name, code and day, and whether "Never ask me" is on. A name alone says nothing, since any phone can have it. The note goes by itself, but stays until it is pressed if the list isn't the one thirdhand knew last. That it knows from a file of the person's own, which a program can change too, so it only helps.
- The tick isn't offered if thirdhand runs as administrator, if Windows lets administrators' programs through without asking (`EnableLUA` or `ConsentPromptBehaviorAdmin` is `0`), or if its question comes on the ordinary desktop, where some programs may press it (`PromptOnSecureDesktop` is `0`). Nor with [Administrator protection](https://learn.microsoft.com/windows/security/application-security/application-control/administrator-protection/) on, until that was tried.
- Where the list wasn't written, as when the person says no or Windows refuses a user who isn't an administrator without asking, thirdhand says: "This phone can answer until thirdhand ends. Windows didn't let it be kept."
- A phone that was taken off doesn't count from then on, and Windows asks once more to take it off the list. If the person says no to that, thirdhand says that it is back after a restart.

**The limit.** Microsoft counts this question of Windows' as a help and [not as a wall](https://www.microsoft.com/en-us/msrc/windows-security-servicing-criteria). As Windows comes, some of its own programs get these rights without a question, and there are known ways to misuse them. "Always notify", or an account that isn't an administrator's, closes those. An agent that runs as administrator can write the list. And any program can start the same `reg.exe` with a phone of its own, or to turn on "Never ask me": Windows' question names `reg.exe` and not who started it, and somebody who has just seen it from thirdhand may say yes. So thirdhand's window says before it: "Windows asks once now, about “Registry Console Tool”. Say no whenever it asks that and you haven't just changed something in thirdhand's settings." The note at each start shows both, and the number in each question shows such a phone. Neither stops it.

### "Never ask me" by hand

It is a choice in thirdhand's settings on that PC, and lasts until thirdhand ends or it is turned off. thirdhand then says yes once to each question, for every program that connects, since it can't tell them apart. Beside it stands: "This counts for every program on this PC that uses thirdhand, until thirdhand ends. Rules you made in PurePoint don't hold for other programs."

- A "never" among this PC's own rules still refuses, and so does one that came with the call. A program that connects by itself brings none.
- Connecting a phone, ending a stop and going back a version are still asked. While the PC is locked it lets nothing through.
- PurePoint's own "Never ask me" turns nothing on here, and PurePoint says where to set it.
- **It answers no question that was open already** as it was turned on. That one waits for the person.
- **The stop turns it off**, however it was turned on. It stays off when the person lets agents go on.
- The settings and `status` say that it is on. Turned off, it is off at once.
- **[later]** It can be kept after a restart, in the list above and with a tick of its own. Turned off, Windows then asks once more to take it off the list. If the person says no to that, thirdhand says that it is on again after a restart.

### Later: a phone turns on "Never ask me"

**[later]** The second step after the first version. How it travels is written here before it is built. These conditions hold:

- **A signature of its own.** thirdhand writes a statement **S** with a new random `id`, the PC's name, the full words and the end. The phone signs 58 bytes: `dev.thirdhand/never-ask/1` in ASCII (25), `00`, and the SHA-256 of S. So no yes to a question can pass for it, nor the other way round. S has a shape of its own and is no Q, so no phone shows it as a question.
- **It ends after 12 hours at most**, by the clock that nobody can set, and S says when. Whoever carries the messages could hold back that it was turned off, and say that it is off. Only an end bounds that. The one by hand on the PC needs none.
- **The phone shows it only right after the person turned it on in that same app**, never from a notification or a message. thirdhand can't check that, so the phone has to.
- **The phone signs with the key it made for the PC that the person chose**, and never goes by a list of keys that came with the message. It checks that S names that PC. Otherwise whoever carries the messages could show somebody with two PCs the other one's S.
- **S is shown as Q is**: copied once, uncut, as plain characters, and signed only for that copy, once its end was in view, with Face ID, Touch ID or the passcode anew.
- **One S is open at a time.** A new one ends the one before.
- **The PC shows that it is on**, by whose phone and until when, in the settings and in `status`, and thirdhand tells the other connected phones. So one tap that was deceived doesn't go unnoticed for 12 hours. That the phones hear of it needs a PurePoint that passes it on.
- **S counts once, for 5 minutes at most.** Turning it off, a stop, taking that phone off and thirdhand's end each end one that is still open, so a signature that was held back does nothing later.
- **S says all that it opens**: every program on this PC, until when, and that rules made in PurePoint don't hold for the other programs.
- **PurePoint's setting alone does nothing**, since any program of the person's can write it. Each time needs a new signature by a phone that is connected.
- Taking that phone off ends it at once. Turning it off needs no signature. What the one by hand doesn't let through, this one doesn't either, and it never turns on "Agents may go on working while this PC is locked".
- **The limit:** one deceived tap opens everything until it ends, where a yes to a question opens one step.

### What PurePoint has to do

- **It names `dev.purepoint/signed-question` only once it can do all of this**, as far as it isn't marked as later. Today it would take such a question for one that anyone may answer, and give it to the agent. No agent gets it, and PurePoint's own "Never ask me" doesn't answer it.
- **One connection for each chat**, whatever the person set for the tool. Otherwise one agent's 12 hours would be everyone's. When PurePoint ends a copy that nobody used, its yes ends too.
- **[later]** **A question can rest**, and PurePoint names `dev.purepoint/resting-question` too once it can do that. What part 4 asks of PurePoint for that holds here too. Each time it is opened a new Q comes, with a new `id`. Without a Q the phone shows part 4's fixed words and never a yes. What PurePoint adds stands under "PurePoint says". Once no phone is left that can answer, a question that rests is over.
- **Q passes as it came.** If something in it would have to be taken out, such as a saved value, PurePoint drops the question and sends a plain `cancel`.
- **Every phone in `dev.thirdhand/keys` gets the question**, confirmed in PurePoint or not. PurePoint passes on only a yes whose key is among them, so no other phone can use up the one try. It notes which phone has which key as one connects, for the notification, and the phone can tell it anew.

### Tests

Each has a planted fault that it has to notice. These are the first version's:

| What comes | What has to happen |
|---|---|
| the example below | taken, with its key connected and its Q open |
| the same with another byte in Q, A, the key or the signature | nothing is done |
| a word that wasn't offered, `job` among them, with a right signature for it | nothing is done |
| a question for which a yes for longer could be had: for a new app, a new website and a button that isn't known, each | `offers` is `["once"]`, and neither Q nor the window on Windows says anything of such a yes |
| a right signature by a key that isn't connected, or was taken off while the question was open | nothing is done |
| an answer to the question before, or to one of another PC | nothing is done |
| the same answer twice | the step is done once |
| one after the 600 seconds, with the PC's clock set back | nothing is done |
| 600 seconds without an answer, from a client that names `signed-question` alone | `ended` says `time` and never `rests`; the call with `ended` gets its result, and no step is done |
| a right signature at 601 seconds, and `again` then | nothing is done, and no new Q comes |
| the same question from the same connection 9 and 11 minutes after no answer | the same answer and nobody is asked; asked |
| a second question while one is open on a phone, from another client with the extension and from one without | refused at once with the sentence, nobody is asked, and nothing of the first is told |
| a question for a phone while the window has one of its own, and while another waits behind that one | the same |
| a yes, then something changes before the step, and another program asks in that moment | the first is asked once more, and the other is refused |
| the same in the 10 seconds after the window's yes | the other is refused, and the step is done once |
| the second one again, once the first is over | asked |
| a call whose first step was done, and whose second is refused like that | the receipt of the first, and the second told as not done |
| the PC locks between the question and a right yes, and is unlocked before the yes in half the rounds | `ended` says `locked` within 2 seconds, and nothing is done |
| the same, and Windows' word of the lock is kept from thirdhand (a planted fault) | the same |
| the window's yes, then the PC locks, then `ended` with its `id`, still locked and unlocked again | nothing is done, and the result says that it was locked |
| the PC locks while a key is being looked at | `connect` says `locked`, and nothing is connected |
| `ended` with `time`, with `stopped` and with `locked`, then the call with an older `requestState` | a JSON-RPC error with `refused`, and no step is done |
| "Never ask me" turned on by hand while a question is open | that one still waits for the person, and the next one is answered |
| "Never ask me" on, then the stop, then agents may go on | it is off |
| `thirdhand mcp` of one chat ends | the phones stay connected, and "Never ask me" stays on |
| a step while the PC is locked, also with "Never ask me" on by hand | nothing is done, and nobody is asked |
| the window's yes at 599 seconds, then `ended` with its `id` 5 seconds later | done once |
| one after the window's no, after a stop, after a restart | nothing is done |
| the window's yes and the phone's at the same moment | the step is done once |
| the window's yes, then a plain `cancel`, `ended` with another `id`, or the phone's no | nothing is done |
| a wrong answer, then the window's yes | the step is done once |
| the window's no, then the phone's right yes | nothing is done |
| the window's yes, then `ended` with its `id`, after 9 and after 11 seconds | done, and not done |
| `notifications/cancelled` for the request that brought the question | the window goes, and nothing is done |
| `answered-by: person` without a signature | nothing is done |
| a client that says `full`, "allow", or "Never ask me" | the person is asked as before |
| a client that says "never" | refused, also with a right signature, and with "Never ask me" on |
| a client with the extension, and no phone connected | the window alone, for a minute |
| on the phone: a field too many in Q, or 16,385 bytes | no question |
| on the phone: `words` with a change of direction, a line break, a link | marks and plain characters |
| on the phone: a yes before the end was in view, without Face ID or passcode, or by a Face ID from just before | no signature |
| **on the phone: another Q between reading and Face ID** | the signature is for the one shown, or there is none |
| on the phone: the end of this Q between reading and Face ID | the view closes, and no signature is sent |
| a key exchanged on the way while connecting | none of the three is the phone's, in each group |
| three groups right and one wrong; "None of these"; a program's click; a key | nothing is connected |
| `connect` without **Connect a phone**, or a second key in the 5 minutes | `not-open`, `busy` |
| `connect`, all four groups right | `"kept": false`, and no file and no registry value has changed |
| thirdhand ends and starts again, then a right signature by a phone that was connected | nothing is done, `phones` is empty, and "Never ask me" is off |
| a list in the registry's place, written there by somebody else | nothing is read from it |
| a name with quotes, a line break and a change of direction | shown as plain characters with marks, in the settings and in the question about it |
| **Connect a phone** with 16 connected, then `connect` | the settings say to take one off first; `not-open`, and the 16 stay as they were |

By hand, on a real PC and iPhone: connect, answer from another network, say no, take the phone off, restart, see that the phone says it isn't known, and connect it again.

**[later]** These come with their parts:

| What comes | What has to happen |
|---|---|
| `job` with a signature for `once`, or a word that wasn't offered | nothing is done |
| a phone taken off after it said `job`, between two steps of a call | the next step is asked about |
| a right signature at 601 seconds, then `again` | nothing is done, and a new Q comes |
| `job` offered without that line, also where an app's text holds its words | the question isn't sent |
| a name with quotes, `/f`, a line break and a backslash at its end | the list holds this one phone with this name, and nothing else changed |
| a list that the person's own programs can write, one whose key belongs to the person, one that lets them change its rights alone, one with more than 16 phones, and one that is damaged | no phone is connected, and `status` says so |
| two phones of one name, at the start | the note says two, with both codes |
| `reg.exe` refused, by the person or by Windows | the phone is connected until thirdhand ends, and thirdhand says that it isn't kept |
| a signature for a question used for "Never ask me", and the other way round | nothing is done |
| the signed "Never ask me" after 5 minutes, a second time, after it was turned off, after a stop, and by a phone that was taken off | it isn't on |
| the same after 12 hours, with the PC's clock set back | it is off, and the next step is asked about |
| the same after a second S was made, by the first one's signature | it isn't on |
| the same, on, then the stop, then agents may go on | it is off |
| the same, turned on while a question is open | that one still waits for the person |
| on the phone: a statement that comes by itself | nothing is shown |
| on the phone, connected to two PCs: the other PC's statement, with that one's key in the list beside it | no signature |
| on the phone: a statement with a change of direction, and a yes before its end was in view | marks, and no signature |

By hand, once the list is kept: restart, and answer again.

**An example** for both sides, made with a key that was thrown away. Its Q offers `job` and has the line for it, which the first version never sends. It checks the bytes, the signature and what the phone can read all the same. The signature was made with OpenSSL. That CryptoKit's `rawRepresentation` has r and s in this order isn't in Apple's documentation, so the phone's side checks it with this. Q is one line:

```json
{"v":1,"id":"AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8","computer":"Office PC","heading":"An agent wants to do this in Notes:","words":["Click “Tidy up”.","Window: Notes","The program that asks says it is for: Release notes","“Allow for up to 12 hours” is for this button, also with other things filled in, and for everything that asks through the same connection. It ends sooner when that closes.","1 phone can answer on this PC."],"offers":["once","job"],"seconds":600,"ends":1798502400}
```

| | |
|---|---|
| SHA-256 of Q | `db0df265d6d176628499849f224e791eb50ed29e7917848ec86051437542bec3` |
| A, for `once` | `6465762e746869726468616e642f616e737765722f3100db0df265d6d176628499849f224e791eb50ed29e7917848ec86051437542bec301` |
| key | `BK_zAKXBczeZBhH_-8CKAaA4i0qdLwgbcT62t99VKSeKiQ5CRrYr6K3zBJVMKX5zYW0dpnaj_I2SYlsSV5my0B0` |
| key ID | `kau9L4tyjceMnbE_P56Mu6VyD1sHl-f5yoYT5T0_PPI` |
| code | `732V-OZYB-VG52-HCVZ` |
| signature | `rnpvsoENlyoRAiKI7GV--vpAEzd-pT3NEJ2rLSZUhqZgJ193sw-Kmnd98O3Be6Eqafse5FgfryTmcXP6E6va4Q` |
