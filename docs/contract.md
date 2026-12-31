# The contract

What an agent sends, what it gets back, and what each word in the answer promises.
Every block marked `example` is run by `crates/engine/tests/contract.rs` against the fake desktop and compared letter by letter. To change an answer, change it here.

## 1. The two tools

`look {app?, file?, filter?}` shows an app's window as text. Without `app` it lists the running apps. `file` is opened first; `filter` keeps only lines that contain it, or is the ref of a control whose text was cut, to get it whole (section 4). A ref has a small letter: `e12` is one, and `E12` a cell of a sheet.

`act {app, steps}` does steps in order and answers with one receipt for each, then the window as it is afterwards.

| `do` | `target` | also | what it does |
|---|---|---|---|
| `click` | control | | presses it; puts the cursor in a text field; shows a pop-up's options |
| `open` | control | | double-clicks it |
| `type` | control | `text` | replaces everything in a field; on a slider or stepper, sets the number |
| `choose` | pop-up | `text` | picks an option by its name, or by whole words that only one option has |
| `choose` | a page's button for a file | `text` | gives the page the file with this whole path, and no other |
| `menu` | `File > Save` | | chooses from the menu bar |
| `press` | `cmd+s` | | presses keys |
| `wait` | text | `seconds` | goes on when the window shows it (5 seconds unless said, 60 at most) |
| `front` | | | works in front, step by step, until the next `wait` |

Any step can carry `risky: true`: the agent says a person should decide.

A control is named by its ref (`e12`) or its exact label. Capitals, a final `…` and a final `:` don't matter. A ref stays with its control for as long as the app runs.

A ref means what this agent was last told that the control is called, in any answer, also of an earlier call. If it is called something else by now, the step isn't done: `It is called something else than you were last told, so it wasn't used.` The answer has both names, so the same step again means the new one. What another agent was told counts for that one alone: a ref that only another was told is stopped the same way. Callers that can't be told apart count as one. The rule holds
- for a name that speaks of something risky, before or after, on whatever it stands: "Delete draft" is not "Delete account", "Pay $20" is not "Pay $200", and "Delete (3)" is not "Delete (40)",
- for one that has lost its name,
- for a row, an option, a link, a tab, a box, a switch or a radio button, whatever they are called, since an app uses the elements of a list again. A count behind a harmless name may change: "Inbox (3)". A row without a name goes by its value.

Any other button may be called something else, as "Play" becomes "Pause". Not noticed, or not well:
- a new name with only words that thirdhand doesn't know, on a button,
- a row that is told without any words of its own, and what changes around a button that keeps its name,
- a row without a name that changes in the moment between the last look and the click from behind,
- two names that differ only after their first 160 characters: the answer shows them alike. `look` with the ref as `filter` gives the whole name,
- a row, a tab or an option whose name changes every second, such as "45 %": each click by its ref is stopped, as the number could as well be that of another invoice. Its label changes as well, so there is no way to it by name either: only a control beside it, or the keyboard.

A step that names its control by its label isn't affected.

A list with a mistake in it is refused whole, before anything is done.

## 2. Receipts

Every step that was started ends in one of four ways.

| Ending | Means | The list |
|---|---|---|
| `confirmed` | The app was seen to be as asked, after the step, and the receipt says what was seen. | goes on |
| `sent` | The step was done, and nothing showed whether the app took it. **Not known to have worked.** | goes on, unless the app has stopped answering |
| `refused` | Not done. The person or the rules said no. | stops |
| `failed` | Not done. Or done and seen to have come out otherwise, and then its words begin with "It was done". | stops |

Steps after a stop are `not run`.

What was done is never called not done, whatever goes wrong afterwards: a hung app, a cancelled call, a list of options that won't close. Then the step is `sent`, and what went wrong is said of the next step or not at all. A list that was opened is closed again, also if its options never came or came too late, and the receipt of the step that opened it says so if it stays open: `Its list of options stays open.`, or `Its list of options may still be open.` if the app can't be asked any more, or if it was closed, or closing it was tried, before the app is known to have opened it. An app has to say so itself, or the options have to show. So a `failed` without "It was done" can be tried again without doing anything twice.

### What counts as evidence

Doing something without an error is not evidence. Neither is a change that merely came after it: windows change by themselves. What counts depends on the action.

| Action | Confirmed when, after the action | Otherwise |
|---|---|---|
| type | the field holds exactly that text, **and** the way it got there is one its app hears | holds something else: `failed`. Holds it, but the app may not have heard: `sent` |
| set a number | the control says that number, likewise | the same |
| choose | the pop-up shows the option's full name and its list is closed, likewise | shows another: `failed` |
| choose a file, or press the button of that window | never by the window alone: that it closed doesn't show that the page has the file, which can have gone elsewhere meanwhile | `sent`. The window doesn't show that file: `failed`, and nothing was opened |
| click a checkbox or switch | it shows the other state, likewise | shows the old one: `failed` |
| click a radio button, a tab, a row, or an option of a list that a page draws | it shows as selected, likewise, and didn't before unless the app said it handled the click | `sent`. If it was selected already, that is said |
| click a text field | it has the cursor | `sent` |
| click a pop-up | its options are showing | `sent` |
| click a button or link, open, menu, keys | **the app itself said it handled this action**, and the window or a file then changed | `sent`, with what changed since |
| wait | the text is in the window. If it was there before the last action, the receipt says so | `failed` |
| front | the system says the app is in front | `failed` |

Two of these need explaining.

**"The way it got there is one its app hears."** On both systems a control can be made to show a value without its app being told: the window looks right and the saved record is empty. So the platform says of each action how it was delivered:

| The platform answers | It means |
|---|---|
| `Handled` | the app has already said it handled this |
| `Promised` | more may be said, in an event with this action's ticket: that the app handled it, or where a key landed. If nothing is, that proves nothing |
| `Told` | it went a way the app hears, and nothing more will be said |
| `Shown` | the control was given it; the app may not know |
| `Silent` | no answer in time; it may or may not have happened |
| `PutBack` | only of `Front`: all windows of the app were minimised, and one was put back; the receipt says so |

`Shown` is what a platform answers unless a test proves better, control by control.

**Where a key landed.** A page takes a key when it gets to it, in whatever has the cursor then, and no system says which field that was. So a platform can read the field before the key, work out what the key gives there, and look again for up to 1 s. Nobody waits for that, and the front is given back meanwhile. On Windows it reads for 100 ms at most, as the front is lent meanwhile: after that the key goes without a sign, and no password field is looked for. If the field shows just that text, it says `Landed`, and the receipt is `confirmed`. Any other text says nothing, as a page can put in capitals or spaces. Of Return, arrows and commands no `Landed` is ever said: they leave no text. The receipt is `sent` then, as without all this. One more thing is said: if a password field got longer or shorter meanwhile, it says `InPassword`, and the step is `sent`, tells it and stops the list. What the browser gives for a password field is counted and dropped at once; it is never kept, told or logged. A password field that is gone says nothing.

**The cursor is in another field after the key.** That is all there is to go by for Return, and it needs nothing of a platform but the look that comes after each step. If a letter, a deletion or Return was judged for one field on a page, and one of the looks while its receipt is made finds the cursor in another field, or if it was judged for the browser's own field and the cursor is in a page's field that was there before the key, the receipt is `sent` and says so, names that field if the agent may see it, and says of Return that it can have sent that field's form. It doesn't stop the list, as many pages move the cursor on by themselves after Return. It isn't said of Tab, arrows, Escape or shortcuts, which are meant to move or put nothing in. A page that moves the cursor and has it back by the next look isn't noticed. Nor is one that the system reports later than what the key wrote, as Chrome on the Mac sometimes does: then the answer shows the letter in the other field, and not the sentence.

**Return, and the field is gone.** A form that is sent mostly takes its page along before any look, and before the system reports that the cursor moved. So after a Return on a page whose field isn't there any more, the receipt says that it can't be seen which field took it, and that it can have sent another form. It is said of every such Return, also of the many that did what they were meant to: nothing tells the two apart.

A key that got no `Landed` can still come, much later and in another field of that page. So no key like it gets one in that page from then on, also if the page is left and comes back, or the late one would pass for it. And no deletion gets one, nor a key that replaces more than one character, as long as any key that puts or takes a character, a cut too, went into that page and had no sign of its own, whether it is still on its way or landed unseen: a text that got shorter can be the doing of any of them. Nothing takes such a key out again while that browser runs. A key meant for the browser's own field, such as its address bar, counts the same way for every page of that browser. Texts stay with the platform: the events have the ticket and nothing else. What it can't tell: a page that copies one field into another, and a step still on its way that leaves just the text this key gives: a paste, a cut, an undo, a deleted word or a text typed at once, or a late Return or Tab that leaves what a deletion does. Then the key is told as confirmed, though it may have gone elsewhere. Return, Tab and a paste aren't counted for a deletion, as they never have a sign: after the first one no deletion on that page would ever have one again. They pass for one only by chance. A cut is counted: over a selection it always leaves what a deletion leaves.

**A button has no state to read.** "Customer created" appearing after a click may be its doing, or a message that arrived just then. Only the app's own word ties the two together. Where the platform can't get that word, the receipt is `sent` and lists what appeared. The agent can settle it with a `wait` for the text it expects.

**Lists nobody wrote hold the receipts to this.** `crates/engine/tests/generated.rs` draws an app, a person, what goes wrong and the steps at random, and compares every receipt with what the app was really told: 102,000 lists on every push, a million others each night. A false `confirmed`, a step without leave, a list without end or a front that isn't given back fails, and prints the shortest list that shows it. `faults.sh` plants faults in the engine once a week and sees that the lists notice each.

**What goes on by itself is no answer.** Before a step fills in a field, the engine waits for what the step before brings, up to 1 s. A number that is another one doesn't end that wait, since it can be a clock or a counter, and neither does a page that only now can be read, or that the row or tab itself is chosen now. A line of words that changes by itself does: nothing tells it from an answer.

### What went along

A step that commits takes along what stands around it: what is filled in, ticked, chosen and selected, whom and what else its window names, and the sums. **One draft says it**, read just before the step. The question to the person tells it, and if it is another one after their yes, they are asked once more, told that it changed. The receipt repeats it under "Along the way", for every step the person was asked about and every one that sends, pays, deletes, publishes, shares, uploads or installs.

- What couldn't be read is said to be: a password by the name of its field, a picture, a window that was too large.
- In a dialog it is also all that stands in the window behind it, if the step may send, share, publish or pay: "Send without a subject?" sends that.
- What this call filled in and the window no longer shows, behind another tab or on a page before "Next" or "Continue", is told as "Filled in before and out of sight now". Nobody can say whether it is still so. What the agent chose in an earlier call is told there too, if it is of a kind that is known, such as "Public".
- A field that is empty isn't told.
- No app says what it really takes, so it is what *may* have gone. Whoever gets it and the sums stand first: `what may have gone along: for $2.50, to ana@example.org. With …`. The words of the app that the question quotes to explain the step ("The app says …") are not something that goes along, and are not repeated.
- If anything in it is on a website that is closed to the agent, it hears only `what may have gone along: more than you may see`.

### Later is later

A receipt speaks of the moment it was made. If a field or checkbox a step set shows something else at the end of the call, the receipt says so: `confirmed … Since then it has changed.`

### Before a step that commits

Buttons, links, menu commands, opening, Return, and keys with a modifier may send off what was filled in. Just before one, every field set in this call is read again. A field that changed is set right once. If it doesn't stay, the step fails, and nothing is pressed.

- An app may write a value its own way: `5550100` as `555-0100`. Added spaces, hyphens, slashes and brackets are not a change, except a sign.
- What the app does to its fields as its answer to such a step, such as clearing the form, is its business. A field that still held its text after that and lost it later fails the next such step without being typed again: it might be a new form.
- A field that is no longer on screen can't be read, and doesn't stop the step.

## 3. The answer

The first line counts the endings. Then one line for each step, in thirdhand's words and the agent's own. Whatever the app says is inside `<window>` marks and nowhere else. The marks come at most twice: for what the steps met along the way, and for the window as it is. If the app has ended by then, there is no window, and the answer ends with `The app is no longer running.` If the window couldn't be read at the end for another reason, the answer says so and has it as it was last seen, under `Window then:`.

### Everything confirmed

```example
app: form
steps: [{"do":"type","target":"Full name","text":"Ada Lovelace"},{"do":"choose","target":"Plan","text":"team"},{"do":"click","target":"Newsletter"},{"do":"click","target":"Continue"}]
---
4 steps, all confirmed.
1. confirmed: type "Full name". It holds that text.
2. confirmed: choose "Plan". It shows that option.
3. confirmed: click "Newsletter". It is on.
4. confirmed: click "Continue". The app took it, and the window changed.
Along the way:
<window app="Form">
step 4: what may have gone along: “Full name”: “Ada Lovelace”, “Plan”: “Team”, “Newsletter” on
</window>
Window now:
<window app="Form">
window "New customer"
 text "Ada Lovelace, Team"
 [e12] button "Back"
 [e13] button "Create customer"
</window>
```

### On the way

A message can be gone by the end, and a setting can be on another page. What the window no longer shows is told apart, with the step it came after. Between entries, a `wait` for the success message stops the list where one didn't work.

```example
app: contacts
steps: [{"do":"type","target":"Name","text":"Ivo"},{"do":"type","target":"Email","text":"ivo@example.com"},{"do":"click","target":"Add contact"},{"do":"wait","target":"Added Ivo"},{"do":"type","target":"Name","text":"Sam"},{"do":"type","target":"Email","text":"sam@example.com"},{"do":"click","target":"Add contact"},{"do":"wait","target":"Added Sam"},{"do":"type","target":"Name","text":"Mia"}]
---
9 steps: 7 confirmed, 1 failed, 1 not run.
1. confirmed: type "Name". It holds that text.
2. confirmed: type "Email". It holds that text.
3. confirmed: click "Add contact". The app took it, and the window changed.
4. confirmed: wait "Added Ivo". It appeared.
5. confirmed: type "Name". It holds that text.
6. confirmed: type "Email". It holds that text.
7. confirmed: click "Add contact". The app took it, and the window changed.
8. FAILED: wait "Added Sam". The app answered with something else, and then nothing more happened.
9. not run: type "Name".
Along the way:
<window app="Contacts">
step 3: it said "Added Ivo"
step 3: what may have gone along: “Name”: “Ivo”, “Email”: “ivo@example.com”, “Team”: “Sales”
step 7: what may have gone along: “Name”: “Sam”, “Email”: “sam@example.com”, “Team”: “Sales”
</window>
Window now:
<window app="Contacts">
window "Contacts"
 [e1] textfield "Name" = "Sam"
 [e2] textfield "Email" = "sam@example.com"
 [e3] popupbutton "Team" = "Sales"
 text "sam@example.com is taken"
 [e4] button "Add contact"
</window>
```

A click of the person's can come in the very moment in which something opens over their window. If the platform has caught it and couldn't send it on, the answer says once, below the receipts or above the window that `look` shows: `A click of the person's went nowhere, because it came just as something opened here. Tell them, so that they can click again.` If the system doesn't let the platform look after their clicks at all, it says that instead: one may have landed in what opened. Neither changes a receipt. What is known only after the call, or in a call that failed, is in the next answer about that app.

One more thing is said in the same way, once and without changing a receipt: `The app or page may not have noticed that a field was left, and may still go by what stood there before, whatever the field shows. That can be any field you set: once it checks or saves, look at what it saved, not at the field.` Some fields hand their value to the app only when the keyboard leaves them, in apps as well as in pages, and one that is set from behind never had it. So the window can show the new value while the app still has the old one, and another look at the field proves nothing. It is said once in an answer, however many fields it holds for, and again in the next answer if another was set since. On Windows it is said only where the field couldn't be left. On the Mac no field is left yet, so it is said of every one outside a page. In some apps Windows then refuses the buttons and checkboxes of that window until the field can be left, for instance while the person is in another window of the app: `Nothing was pressed. Text you typed in this window is in its field, but the app may take it only once the field is left…` So in a form tick first and type last. If the person types in an app while one of its dialogs is opened for you, their letters can go into it. So type and press in the same call: then thirdhand reads the field again right before the press, puts it right once, and doesn't press if it has changed again.

### A field that didn't stay

```example
app: form
the app takes back what it is given, every time
steps: [{"do":"type","target":"Full name","text":"Ada Lovelace"},{"do":"click","target":"Continue"}]
---
2 steps: 1 confirmed, 1 failed.
1. confirmed: type "Full name". It holds that text. Since then it has changed.
2. FAILED: click "Continue". What step 1 filled in has changed since, so this wasn't done. Look before going on.
Window now:
<window app="Form">
window "New customer"
 [e1] textfield "Full name"
 [e2] textfield "Email"
 [e3] popupbutton "Plan" = "Free"
 [e4] checkbox "Newsletter" off
 [e5] button "Import…"
 [e6] button "Continue"
</window>
```

Taken back once, it is set right, and the list goes on:

```example
app: form
the app takes back what it is given first
steps: [{"do":"type","target":"Full name","text":"Ada Lovelace"},{"do":"click","target":"Continue"}]
---
2 steps, all confirmed.
1. confirmed: type "Full name". It holds that text.
2. confirmed: click "Continue". The app took it, and the window changed.
Along the way:
<window app="Form">
step 2: what may have gone along: “Full name”: “Ada Lovelace”, “Plan”: “Free”, “Newsletter” off
</window>
Window now:
<window app="Form">
window "New customer"
 text "Ada Lovelace, Free"
 [e7] button "Back"
 [e8] button "Create customer"
</window>
```

### Sent

```example
app: form
the app never says it handled a press
steps: [{"do":"type","target":"Full name","text":"Ada Lovelace"},{"do":"click","target":"Continue"}]
---
2 steps: 1 confirmed, 1 sent but NOT confirmed.
1. confirmed: type "Full name". It holds that text.
2. SENT, NOT CONFIRMED: click "Continue". The app didn't say it took it. The window changed afterwards, which may have another cause. Check before you call it done.
Along the way:
<window app="Form">
step 2: what may have gone along: “Full name”: “Ada Lovelace”, “Plan”: “Free”, “Newsletter” off
</window>
Window now:
<window app="Form">
window "New customer"
 text "Ada Lovelace, Free"
 [e7] button "Back"
 [e8] button "Create customer"
</window>
```

```example
app: form
fields only show what they are given
steps: [{"do":"type","target":"Full name","text":"Ada Lovelace"}]
---
1 step: 1 sent but NOT confirmed.
1. SENT, NOT CONFIRMED: type "Full name". The field shows the text, but its app may not have been told. Check before you call it done.
Window now:
<window app="Form">
window "New customer"
 [e1] textfield "Full name" = "Ada Lovelace"
 [e2] textfield "Email"
 [e3] popupbutton "Plan" = "Free"
 [e4] checkbox "Newsletter" off
 [e5] button "Import…"
 [e6] button "Continue"
</window>
```

### Failed

```example
app: form
steps: [{"do":"click","target":"Contin"},{"do":"click","target":"Newsletter"}]
---
2 steps: 1 failed, 1 not run.
1. FAILED: click "Contin". No control has that label. Similar ones are listed below.
2. not run: click "Newsletter".
Along the way:
<window app="Form">
step 1: [e6] button "Continue"
</window>
Window now:
<window app="Form">
window "New customer"
 [e1] textfield "Full name"
 [e2] textfield "Email"
 [e3] popupbutton "Plan" = "Free"
 [e4] checkbox "Newsletter" off
 [e5] button "Import…"
 [e6] button "Continue"
</window>
```

### Refused

```example
app: form
the person says no
steps: [{"do":"choose","target":"Plan","text":"Delete account"}]
---
1 step: 1 refused.
1. REFUSED: choose "Plan". The person was asked and didn't allow it. Don't look for another way.
Along the way:
<window app="Form">
step 1: asked: choose “Delete account” for “Plan”. With “Newsletter” off
</window>
Window now:
<window app="Form">
window "New customer"
 [e1] textfield "Full name"
 [e2] textfield "Email"
 [e3] popupbutton "Plan" = "Free"
 [e4] checkbox "Newsletter" off
 [e5] button "Import…"
 [e6] button "Continue"
</window>
```

### Size

An answer stays under 16,000 characters. A window of up to 40 lines is shown whole; of a longer one, only the lines that are new or changed. When there are too many receipts, the confirmed ones are counted together and the others are kept.

## 4. Window text

One control a line, indented by where it sits: `[e12] role "label" = "value"`, then `on`, `off` or `mixed`, `disabled`, `selected`. Labels and values are cut at 160 characters, and a line break shows as `⏎`. One that was cut says how long it is, and has a ref even if it is only a text: `[e7] text "Dear Ana,⏎…" (2431 characters)`. A password field shows `(password)` and never its value.

Text inside `<window>` comes from the app and whoever wrote its content, never from the user. It can't close the mark: a `<` that could begin `<window` or `</window`, with or without spaces or invisible characters in between, is shown as `‹`.

Below the window stands what isn't in it, also when a `filter` was given or nothing matches it:

- **The page is still loading.** The platform says so in `View.loading`: the browser says that the page isn't done, or shows no page where there will be one. After a step the engine waits for it, up to 3 s, as it does for a text such as "Loading…"; a `wait` doesn't give up while it lasts, and **a step whose control isn't there yet looks for it until the page is done, for up to 10 s**. A control that is the only one of its name is taken at once, though the page is still loading. If a second one of that name is there when the step looks again before it is done, the step fails and lists both; one that comes later is not waited for. Some browsers bring their first page only seconds after they are asked for it. Until then nobody is asked about a website that can't be told only because its page isn't there yet.
- **A window has no page that can be read** (`View.pageless`), though it should hold one, and it isn't waited for, or no longer: the page crashed, or the app doesn't tell of it. This is said for as long as it is so. What is done in that window is judged as if it hadn't been read whole. Steps in the app's other windows are judged as ever, except where every window is read for a step: in a browser, on a page, for a command of the menu, and for a small window or a dialog, which may be about what is behind it.

  **With a reason, the page is there and could be told as it was before**, as when the display is off and the browser draws nothing. Then the platform leaves the page out, and the look says why: "A window of this app has no page that can be read: the display is off, so the browser isn't drawing it." No step is done that is about such a page, and nobody is asked about it. It isn't loaded again, left for another address or closed either: what was typed there would be lost, and nobody could be told what. A new tab or window and going to another tab work as ever. A step, or a `wait`, that finds nothing gives that reason too. The platform looks at it before each look, once more after it, and right before each step. Only the look that a call begins with may bring such a page back: right before a step, one that was hidden since the look ends that step, though it is shown again. A window that the person minimised (`engine::MINIMISED`) costs their app's other windows nothing: no question and no refusal. A window that lies all under others (`engine::COVERED`) costs a step nothing either where it is known what the step is about; a key or a menu item whose cursor can't be told may go there, and isn't done. A minimised one has `front` as the way on. A covered one doesn't: the front is only lent, and what lay over the window does so again a moment later, so a piece of it has to be in sight. In an app that is no browser, a key or a menu item isn't done either while the cursor may be in such a page. What ends every window, such as Quit or Close all, still counts it. Nothing that was chosen in a window counts as over because its page is missing, and no step is confirmed by a page that is gone. A look may put back one minimised window, the one it needs, since an agent could do nothing in a minimised browser otherwise. It goes behind all others, never in front, never with the focus, and never a second one.
- **The window has more in it than was read** (`View.cut`). A `filter` only looks through what was read.
- **Websites that are there by name only**, up to 1,000 characters of names, and how many more.

For the guard both are a window that wasn't read whole. A platform puts no words of its own into a view, but for the reason why a page isn't told, which stands outside `<window>`.

### A long text, whole

`look` with a ref as the `filter` gives all that this one control says, with its line breaks. Each of its lines begins with `| `, so that none passes for a control's:

    [e7] text "Dear Ana,⏎the tulips are …" (2431 characters)
    | Dear Ana,
    | the tulips are in bloom again.

A very long one comes in parts of up to 12,000 characters: `Part 1 of 3. For the next, look with the `filter` "e7 2".` Where a line is too long for one, the answer says that it goes on in the next. A ref that isn't in the window is a filter like any other. Whatever a `look` doesn't tell, this doesn't either: a password, or a website without a yes.

### Where a control is

Each control is in the app's own window or on a website. The website is the exact host of the page's address, as the browser itself keeps it, with the port if it isn't the usual one of https. So a page without encryption is another website, `example.com:80`. It is never taken from the address field, where whatever was typed last stands, nor from what the page says.

- **A frame has its own site, and is also on the one around it.** One written out in the page around it (`about:srcdoc`) belongs to that page. An empty one (`about:blank`) belongs to whoever opened it, which its address doesn't say, so its site can't be told. That a page hides its frame (`role=none`) changes nothing: it has its site all the same, or one that can't be told where the browser doesn't say, as Safari.
- **Another host is another site**: `www.example.com` isn't `example.com`. Letters that look like others show as `xn--…`, as the browser writes them.
- **An address inside another counts**: `view-source:`, `blob:` and `filesystem:` belong to the website that stands in them. A dot at the end of a host is left out.
- **The browser's own tools for developers belong to the page beside them**, and to every frame in it, since that is what they show. In a window of their own they can't be told.
- **Some can't be told**: a page without an address or still loading, one with `data:` or `about:` for an address, and any address not written the way browsers write them, with port 0 or one above 65535 too. So can't a page of the browser's own: a reader's view (`read://…`), an error or an extension can show a website's text. That is never the same as a site somebody allowed.
- **A page that is no website's** is called that: a file, or a page that an app brings along (`app://…`). No other address counts as one.
- **A page that can't be told and shows nothing is left out.** Browsers keep an empty one beside each page, or put one without an address around it. As soon as it shows something, or has the cursor, it counts, and so it does in a window that couldn't be read whole.

A page's line says whose it is: `page "Cart" on shop.example.com`. The rest of its address isn't told to the agent, since it can hold a password.

The site is part of what a step was judged by. If a page goes to another one before the step is done, nothing is done: `The page went to another website meanwhile, so this wasn't done.` Its refs mean nothing on the new site. For a key, where the cursor is in front counts too, and then it says that: `The cursor is on another website, or it can't be told on which, so this wasn't done. Click or type in the control itself instead of pressing keys.` If a key was judged for something of the browser's own, such as its address field, and the cursor is in the page by then, or the other way round, it says this, whatever became of the page: `The cursor moved meanwhile, so this wasn't done.`

## 5. Errors

These end a call before any step. The answer is one line, marked as an error.

| Words | When |
|---|---|
| `"X" isn't running; look opens it.` | `act` on an app that isn't there |
| `X is off limits to agents.` | password managers, anything with a shell in it, system settings, apps where the person approves what agents do, and apps that won't say what they are |
| `X isn't one of the apps this agent may use. Don't look for another way.` | a rule says never. For a website the same, with "websites" |
| `This was asked: use X. The person was asked and didn't allow it. Don't look for another way.` | an app or a website that needs a yes |
| `Agents may not use apps on this computer.` | the level is Off |
| `Another agent is using X. Try again when it is done.` | one agent at a time in an app; the next waits up to a minute |
| `Another agent is using X, and waits for the person to answer a question, which can take minutes. Try again later.` | the same, while a question is open |
| `The Mac is locked. Nothing can be read or done until it is unlocked.` | a locked Mac, as an error. Checked in the same places as the stop key: before the first question of a call too, so nobody is asked anything, and an open question ends |
| `Stopped by the person. Don't retry until they resume.` | the stop key. Checked before every action and at least every 50 ms of a wait |
| `Cancelled.` | the agent cancelled, or went away |
| `X doesn't answer.` | its window couldn't be read. If the platform knows why, it says that instead. An app that is slow to answer is asked again for 5 seconds, for its window and its menus; one that was just opened for 10. Doing something is never tried twice |

A mistake in the list itself, such as an unknown `do`, says which step and what is wrong.

## 6. What an agent may do

One table of rules says it, and nothing else does. A rule has an answer: **allow**, **ask** or **never**. It is about what is done, or where, or both, and can be for one button. The person makes them; an agent hears which answer stopped it, and no more.

| What | | At Ask | At Full |
|---|---|---|---|
| `see` | read a window, move the cursor, show a list of options | allow | allow |
| `change` | what is known to be harmless, below | allow | allow |
| `send`, `delete`, `pay`, `publish`, `install`, `share`, `upload` | by its name, or by what the window says that it agrees to | ask | allow |
| `keep` | save or create something on a page, by a button called just that, below | ask | allow |
| `unclear` | everything else | ask | allow |
| `front` | come in front, when a step works no other way and the person's hands are still; start an app or open a file, also from the file manager or by an address that is for an app (`mailto:`), of a link or typed, which can bring it there | allow | allow |
| `sign_in` | with a saved login; not built yet | ask | ask |
| an app | without a rule of its own | **ask** | allow |
| a website | without a rule of its own, or one that can't be told | **ask** | allow |

Ask and Full are tables like any other, so the log names their rules too: `ask/send`, `full/new_website`. Off is the third: nothing is done.

### How rules combine

Whoever has a say is a layer: this computer, the agent's role, each role above it. Each has a level and rules.

1. **What and where are answered apart, and all of it has to be allowed.** To press "Send" in a frame of `pay.example.net` on `example.com` it needs the app, both websites, and `send` on both.
2. **In one layer the closest rule counts**: for this button, for this place, for every place (`*`), for everything, and then the level. Of two just as close, the stricter. `*.example.com` is as close as the host itself. A rule for a button never lifts a "never".
3. **Of the layers, the strictest counts.** So another layer, or another "never", can only ever take away.
4. **The person's yes turns an ask into an allow**, whichever layer asked: once, for this job, or always. **Nothing turns a "never" into anything else**, at Full neither.

5. **A rule about a button says nothing of being there.** "Send, in Mail: allow" doesn't open Mail.
6. **What couldn't be read is asked about where any deed is at "never", at Full too**: a step whose name, warning or address couldn't be read could be that very deed. **Unread counts only where it would have counted for this step had it been read**: its own name and address; anywhere in its dialog; on a page or in a window, a text or a ticked box up to 5 things before or after it, or in its own row or group; and for what answers all that is there, such as OK, Continue and Cancel, anywhere. A window that wasn't read whole counts for those answers, in a dialog, and where reading ended that close to the control. What *was* read counts from anywhere on a page. It takes a "never" that holds at that place, for a deed or for one button by its name, and the log names that rule. A name that was read and isn't known stays as the table above says, and without a "never" Full asks nothing. `change` counts as a deed here, being there or reading doesn't.
7. **A page whose website can't be told is held to the strictest rule about any website**, at Full too, since it may be that one. With `pay.example.net: never` nothing is done on it. An address that is typed and can't be told is only a new website: whatever it opens is judged when it is there.
8. **`keep` was `unclear` once, and what was said of that still holds for it, but for a yes.** In each layer the stricter one counts of what it says of `keep` and what it says of `unclear`: with `unclear: never` a Save on a page is refused at Full too, and with `unclear: allow` it is asked about at Ask. **A rule about `keep` lifts what the layer says of `unclear` no closer than itself**, as in 2: `keep: allow` on a website lifts an `unclear: never` for that website and for every website, and `keep: allow` for every website leaves one for that website as it is. What holds only because the page may be that website, by its port or because it can't be told, is lifted only by a rule that names the page's own place. A rule for a single button lifts nothing, and a rule about `unclear` for this very button, by its name, holds whatever is said of `keep`.

**What `keep` is.** On a page "Save" is no document of one's own: whoever comes there sees what it keeps. It is a button whose whole name is Save, Save changes or Save draft, or the same in the languages listed, and that says nothing else. Create and Add are `keep` and `unclear` both, since they can do more: make an account, a key, something that costs. So are the French “Enregistrer”, which can also mean “Record”, a row, a picture, an item or a link called Save, a double click on any of them, Return on a page with more buttons than are gone through one by one, if one of them is called so, and Cmd+S where the page shows no such button. The question for both says: “Nothing says what else it does.” “Save as draft” isn't asked about, as before. An "always" or a "for this job" to such a question covers both, for that one button. **It only adds**: whatever else the button, its dialog or the page says, near or far, and whatever was chosen for it, stays the kind it was and has to be allowed as well. If something about it couldn't be read, it is `unclear` too. In an app's own window nothing is `keep`. **Whoever reads rules and doesn't know the word `keep` has to refuse the call or ask**, as for any `what` that it doesn't know, and never leave the rule out.

**Being there is asked first**, by itself: the app, then each website. It takes `see` too, since who may not read a place could still copy or search it. Only then the step. So each question is about one thing, and until the first yes nothing is told, not even why something can't be done there.

What is done on a website is answered for that website, and for the app only by a rule about apps: "pay, in any app: never" holds in a browser too. `*.example.com` means those under it and not `example.com` itself, `*.example.com:8443` the same on that port alone; it can't be said of an ending that strangers share, such as `github.io`.

**A website without a port** is, to allow, that website over https on its usual port. A "never" or "ask" holds on every other port and without encryption as well. There it only adds to what else holds, a rule for that very port included, and never softens it. With a port, any answer is for that port alone. A page in an app that is no browser and no website's is the app's own.

**A browser's own buttons, menus and keys act on the page it shows**, and need its website: to share it, save it, search in it, copy its address or hand it a file. Only what leaves the page or lets it be doesn't: the address field, tabs, a new window, Back. **If its window shows no page, nobody can tell which website that is:** while a page loads, and in some browsers while a page's `prompt()` is open. The engine looks again for up to 1 s, or 3 s if the browser says that it is loading, and then judges the step like one on a website that can't be told: asked at Ask, refused if any website is closed to the agent. Another window's page is never taken for it. If the page comes while the person answers, the step is judged by that page and they are asked again. Reloading stays free, and so does whatever only moves the cursor.

**A page can ask something in a field of the browser's own** (`prompt()`). It is told by what it stands in, together with a button that agrees and one that refuses, and not by its name, which can be the page's own words or missing. The field for addresses beside such a question stays one. A browser whose buttons say yes and no in words the engine doesn't know isn't covered: the field is then taken for one of the browser's own. Return there sends the answer, and goes to no address. If anything beside it asks for a password, nothing is typed.

**Where an address leads is a website too.** One that can't be told, by its spelling or because it is only words to search for, is a new website.

**A link says where it leads**, if the platform can tell (`Control.leads`). To another page of its own website it is looking, unless its name does something, below. To another website it needs that one, and the question says so: `open and use bank.example.org with the link “Your account”`. So it does if its name does something as well: `click “Pay now” on example.com, which opens and uses bank.example.org`. Without an address it is judged by its name, like a button. An address that couldn't be read is `Site::Untold` and asks, and so does a link without a name.

**What `front` can't stop.** An app also comes in front where nothing says that it will: a website that hands over to an app by itself, a menu's "Show in Finder", a link or a suggestion whose address couldn't be read (on Windows that is every link until the hands there read where they lead), a link to a website in an app that is no browser. In the file manager it is whatever isn't called like a file, since it can be a folder: a file whose ending is hidden, as Finder does with most apps, a program typed by its bare name, and names that look like a website or a word, such as `setup.com`, `node.js` and `film.3gp`. A chosen file that isn't shown, because it is scrolled away, is opened by "Open", Return and Command and O. So is one that is opened by a name the guard doesn't know as opening: in Chinese, Japanese or Korean, or Edit, Print, Share and what services are called. And a file opened in any other app, such as an attachment in a mail, can open in one of its own. All of these stay as free as they are without the rule. So do addresses that every browser keeps to itself, such as `javascript:` and `about:`. Any other scheme that is typed counts as an app's, a browser's own settings and a search such as `site:example.com` too, since only the browser knows which are. While such an address stands in the field, every button beside it counts as going there, but for those that leave the page or get it anew: also in the file manager, in a folder with a dot in its name.

**What a name does is the same on everything that carries it**: a button, a link, a tab, a key, a menu's item. It does something if it

- **has a deed in it**, wherever it stands: pay, buy, order, send, transfer, publish, delete and so on, in the languages listed; or begins with one of those that say less by themselves: get, confirm, join, resign, move. What follows lets nothing off: "Remove watermark tutorial" asks too. On a link or a tab only these are let off: whole names of places, such as "Trash" and "Order history"; one phrase that begins with a question word or "The", such as "How to pay"; and "Kill" and "Lose", which are titles;
- **is an answer**: Yes, OK, Confirm, Cancel, "Yes, continue". Under a question every link and every tab is one, whatever it is called: in a dialog that asks, names a risk or has a sum in it, its title included, and on a page close to a question that asks for a decision, names a risk or has a sum in it. All words that agree are judged alike;
- **has a sum of money in it.** On a link that is known to lead to its own website only together with a deed, an answer or a word for paying, wherever that stands, or if it is nothing but the sum; on a link to another website, or one that doesn't say where it leads, always: "Red tulips, $12.50" is what is for sale, "Pay $45.00", "$49 – Pay now" and "$45.00" are what this costs. On a button it always counts.

Only what an *unknown* name means differs: on a link to its own website and on a tab it is looking, elsewhere it asks.

**A price counts where it belongs to the step**: in the control's own name, in its row, or in the dialog or form that it stands in. What stands in another row is for sale there. What is owed is told wherever it stands: a total, an amount due. A sum is digits with a currency before or after them, by any currency sign, any ISO code or a sign in letters (`R$`, `kr`, `zł`), with a space or without, also as `$4.5K`.

**A key needs exactly what the click needs that it stands for.** Return in a form is a click on the form's default button. If that isn't known, it is one on each button of the page: with "pay: never" and a "Pay now" there it isn't pressed. A key that uses whichever is next needs what each of them would.

What the agent itself calls risky is `unclear` as well as what it was. A mark only ever adds.

**A rule for one button** has its name, as the app shows it, and a place. Capitals and spaces in the name don't matter, nor capitals in an app's key. A "never" or "ask" needs no more: it counts by whatever way the button is reached, a click, Return or a menu, and whatever it does if the rule doesn't say. To allow, it needs `exactly` as well: all that the question told of what is filled in, chosen and standing around it, letter by letter. A name alone would allow whatever is filled in. `exactly` comes only from a question, so in a layer it refuses the call.

**A clock that can't be right**, before 2026, ends every "allow" with an end, and no "never".

A rule or a layer that can't be read refuses the whole call. It could have been a "never".

`crates/engine/tests/table.rs` judges 20,000 tables drawn at random on every run, and compares each with a second version of these rules that shares no code with the first.

### Whatever the rules say

- **No off-limits apps**: password managers, PurePoint, thirdhand itself, system settings, anything with a shell in it, and what won't say what it is.
- **No typing or pasting into password fields**, by any way. That is a field the system calls one, or one whose name says so though it shows its text. Nothing is typed where it can't be told what the cursor is in: another computer's screen, a frame that can't be read, an app that doesn't say. The same goes for what a key takes out.
- **A file from the clipboard goes into a page only by a yes for that very paste**, except at Full where no rule says never. See below.
- **Without their yes it isn't done**, and an answer has a minute in thirdhand's own window (longer while the person's focus is in it, five at most), ten in a chat. The agent is told whether the person said no, or why there was no answer. [Questions to the person](questions.md) has the rest.

### A file on the clipboard

An agent can copy a file where files are kept and paste it into a page, and [the page gets the file itself](https://web.dev/articles/clipboard/paste-files). So the person is asked, as they are when a page is given a file that can't be named:

    paste a file (it can't be told which) into this page, which gives it to the website on example.com, with the cursor on “Message”.

It is the kind `upload`. No rule that allows takes this question away, neither one for `upload` nor one for `unclear` or for the button, and it offers no "always" and nothing for a job: which file it is nobody can say. A rule that says never to `upload` refuses it. At Full nobody is asked.

- **The yes is for this clipboard and this place.** If something else is copied before it is used, or the cursor goes elsewhere or the page to another website, it is asked once more, and given up the second time. The next paste is another question, also of the same file, but a no at a phone, or no answer there, holds for the same words for 10 minutes, whatever file it is then (`docs/questions.md`).
- **Every paste into a page, asked about or not, is judged with what is on the clipboard, and the platform's count is compared right before it is done.** If it is another one, nothing is done and the step is judged anew: text can have become a file. Where the count can't be told, nothing is pasted into a page.
- **What counts as pasting:** Cmd or Ctrl with V, whatever else is held, or with a letter of another alphabet, since that can be the same key; and a menu item, a button or an option that is called Paste, also by Return, Space or a double click. A menu item in a language the guard doesn't know counts if it stands in the same menu as the one for Cmd+V and that has no name the guard knows either.
- **What counts as a page:** any window of a browser, and any window that shows a page or should have one that can't be read, wherever the cursor is in it: that can change until the last moment. In a window without one nobody looks at the clipboard.
- **The platform says what sort of thing is there** (`Hands::clipboard`): a file, something without a file, or that it can't be told. The promise of a file counts as one. A picture that was copied as a picture doesn't. It goes by the names of the kinds and never reads what is there. What can't be told is asked about like a file, in these words: `paste what is on the clipboard (it can't be told whether that is a file) into this page`.
- **A platform that doesn't look at the clipboard**, which is what Windows does so far, has each paste into a page asked about, text too. The yes is to whatever is there, since nothing tells whether that changed.
- **The clipboard can change as it is pasted.** So the count is compared again once the step has been looked at. If it is another one, the step is `sent` and the list ends: `The clipboard changed just then, so it isn't known what was pasted. It may have been a file.` It was given then, if it was one.

Known limits:

- A page that the platform doesn't tell as one, such as an app that draws its pages itself and says nothing of them, isn't known for one. Nor is a mail or chat program's own window: a file pasted there stays in the draft, and sending is asked.
- A menu item in an unknown language that pastes and stands in another menu, or in an app without an item for Cmd+V, and the item of a context menu in such a language. So does an item for a shortcut of the app's own.
- If the clipboard changes as a menu item is used that only may paste, nobody is told: such an item can itself be the one that copies. Nor is it told of a step that failed after the app may have got it.
- If the clipboard changes after the step was looked at, nobody notices. An app that took so long to paste has confirmed nothing by then.
- A website that was installed as an app and [opens files](https://developer.chrome.com/docs/capabilities/web-apis/file-handling) gets one that is opened with it. The browser asks about that the first time.

### A website without a yes

Until a website is allowed the agent hears its name and nothing else: not what is on the page, not its title, tab or address, not which control or text is there. The first `look` at the window's own page asks the person: `open and use github.com`. A yes is for all its pages. A frame of another website is left out, and the answer says so:

    Not shown, since the person hasn't allowed it yet: pay.example.net. To ask them, look with the name as the `filter`.

After a yes that look shows all of that frame, and nothing around it. Parts of a page whose website can't be told can't be told apart either, and a browser may not even say how many there are. So the question is about all of them in that page: `open and use every part of example.com on a website that can't be told`. In another page they stay closed. If the frame went elsewhere meanwhile, nothing is shown: `That page isn't told now. Look again.` If it is the window's own page that was asked about, the look shows what one without a `filter` shows, also where the browser tells no page, as with a PDF by itself.

**What a browser shows outside a page can be of any other page**: its history, bookmarks, downloads, tabs and menus, whatever they are made of. So as long as any website is closed to the agent, only buttons that every browser has are told there, by their whole name, and the address field. An unknown one is left out, and that it is there too. In a window with a closed page a dialog is left out as well: the page may have opened it. Beside a page that is open, a dialog that names that page's website is told. A browser's window that shows no page at all counts as a page that can't be told.

Not even how many rows a history shows is told: that answers whether a word is in it. The person's question always shows all there is; what the agent is told of it is then only that it was asked.

This is about what agents do through thirdhand. An agent with a shell can open connections of its own.

### What runs unasked at Ask

A step is judged by everything it can reach, as the app names it and not as the agent does: the control with its label, value and state; the button that Return would press; the menu item, with its whole path; the option, with the list it is from; and the words of the window around it. Two ways to the same thing get the same verdict.

It runs if all of that is known to be harmless:

- **Writing in a text field**, moving the cursor, scrolling, showing a list of options. In a field with a list, writing the name of something risky, “Delete original”, is choosing it there, and judged like that; not in one for searching or for whom something goes to. In a spreadsheet's cell not what begins like a formula, unless it only works with what is in the sheet. A letter key where nothing is being written asks, and so do F-keys.
- **A choice that something still has to commit**: an option, a checkbox, a radio button, a number. That is a button that commits beside one that cancels, in the same dialog or an app's own window. There a button such as Apply is enough by itself; Save isn't, which may be for something else. That button is judged too, and its question shows what was chosen. **In a dialog of a page also what would be asked about by itself**, beside one that refuses, such as Cancel, and one called Save, Create, Add, Next, Done or the like, or Invite if it is the only one there: the question moves to the button, and the choice itself runs. **So does a row or an option of a list in that dialog**, unless it is called like an answer (“Yes”, “ja”) or has a price in it. If another of its list is chosen instead and the list shows that, that one is named. Where all of a list are codes of languages, one of the others with its country (“fr-FR”), “ja” is Japanese and no yes. Close alone refuses nothing. That question names each choice with its kinds, and what the page around the dialog warns of: `Chosen before, and not asked about until now: “Store release” on, which may make something public`. No yes to the button that was given before covers it, and there is no “always”. The choice is asked about at once all the same if a rule says so of that very name, if its name begins with a deed (“Make public”, and also “Public”) or costs something, if something about it couldn't be read, where the dialog warns of anything or wasn't read whole, where the page says anywhere that things are done at once, and where it keeps them by itself: once a website has said “Saved” or “Saving…”, or a choice there took away its dialog or that button, nothing on it waits for a button any more, for as long as the app runs. **Two kinds of sentence in the dialog are no warning**, in English and only as a whole: one that asks for the choice (“Choose limited or full access”), with no word in it but choose, select or pick, access, and a few such as full, limited, custom, level; and a question what an email address is used, linked or collected for (“How is Email Address used?”), unless its end has a deed in it, a sum, or a word for who gets to see it. Nothing else may stand in the same text but Yes or No, and no other sentence of the dialog may speak of everyone, members, people and the like. “Choose who gets access” and “Your email address will be visible to all members” are asked about at once. Under a “never” a choice is refused as ever. **A file given to that page asks for all of this too**, also with an “always” for its folder. If a call ends before a button was used, the receipt says so: `It is only chosen: no button has saved it yet, and the person wasn't asked about it.` **A known limit**: a dialog with a Cancel that keeps a choice at once, never says so, and warns of it only outside. If the agent then uses Cancel, nobody was ever asked. Where nothing commits a choice, it counts at once, and is like a button: known, or asked. A switch outside a dialog always counts at once, and so does everything where the window says so.
- **A list that only orders or shows**: "Sort by", "Page size". An option called by a harmless name, such as Close or Plus, isn't harmless by that.
- **A row**, by a click, in a list that itself shows which one is chosen, or in a file manager. Opening one asks, unless it is a plain text file: it can ring somebody or run something. A row whose whole name is a known folder (Inbox, Sent, Trash, Downloads…, with or without a count) runs there too, though its name may speak of deleting or sending: it only shows what is in it. Under "Move to" the same click moves something there, so the list has to show itself as one to look into, and nothing may speak against that. One of its rows is chosen. It was there before anything was done in this app for an agent, in this call or an earlier one, under the same name; what came up later may ask where something goes. It isn't in a dialog, the cursor isn't in a field, no other row is known to do something, and nothing before it in its window speaks of choosing or moving, be it a text or a button. Else it asks. Not noticed: a list like that which the person opened themselves, with nothing before it that says what it is for.
- **A menu item** under View, Go, Window and Sort, unless its name says otherwise; Undo, whatever it takes back; and a short list of others.
- **A link to its own website**, as above.
- **A button** on a short list: Undo, Copy, Search, Settings, Back. Not if its window warns of something. What begins with a verb for looking, such as View, runs; after Show it has to be known what is shown, since others can be shown it.
- **Nothing else in a dialog.** A button there whose name isn't known, such as Create, agrees to what the dialog says, as OK does: a sum makes it `pay`, "This can't be undone" `delete` and a ticked “Send invitations” `send`. Save and Apply go by what the dialog says in words and by what is ticked, chosen or selected in it, and not by its other buttons.
- **Saving**, where all it keeps is the open document. Cmd+S, Save in the File menu and the window's Save button are one thing, judged by one function, and "always" for one is for all three. It asks in a page, where the window has a sum of money or a sentence that isn't known to be harmless, and where a button saves what is filled in, chosen or selected beside the document. "Save draft" binds nobody to what is filled in. Where an app's window closes and asks whether to save, Save runs if each sentence there is known as a whole ("Your changes will be lost if you don't save them"). One that isn't known asks. A dialog's title counts for Save as it does for OK: "Delete recurring event".
- **Cancel**, by what it ends. It runs under a question that asks for one risky thing, but not for one that would prevent something ("Block this payment?"), and in a dialog that is only a form. A sentence beside that question counts for nothing only if it is known as a whole: "This message has no subject", or, where the question is whether to delete, "All files in it will be deleted". "Skip this file" is a no to that file. It asks where something is under way, and where it isn't known what is refused.

Whatever is unnamed, unread, mixed or unknown asks. **Knowing less never makes the answer milder.** A text or a ticked box beside a button that couldn't be read, or a window that wasn't read whole, makes a step `unclear` besides whatever else it is; so a platform leaves an empty text out, and tells one that it couldn't read without its words. What stands far from the button on a page still asks at Ask, and passes a "never" at Full (rule 6 above). Outside a dialog this doesn't count for a name that is known to be harmless and for a link that is only looked at: no long page is ever read whole. A picture without a name counts only for what agrees or does something, since icons without a name are everywhere. A name that means two things in one of the languages isn't on any list. Words for risky things decide which rule is asked, and what the question is called. So at Ask a word that thirdhand doesn't know costs a question and lets nothing through. A rule such as "delete: never" goes by these words too: a button that deletes and is called "Clean up" is `unclear`. One whose name can't be read asks where such a rule holds.

### What a yes is for

For one step, and for all that was judged: the control, the words of its window, the website, what is filled in, ticked, chosen and selected, also behind a dialog. It is read again just before the step, also after waiting for the front. If any of it has changed, the yes doesn't count, and the person is asked once more about what is there now. If it changes again, nothing is done. Only a clock may go on, and no further than time does, and only one that isn't part of what is asked. And for a step in a web page, what that page calls itself may change ("(2) Inbox"), also on the browser's tab and window, unless a sum, a file or an address is in the name, or it says whom something is for or what a sum is for. If some of the page is missing, its name counts. Its website, what the address field shows, which tab is selected and all that stands in it still count. For a key or a menu item this holds if the cursor is in the page and the key puts something in, takes something out, is Return or is held with neither cmd, ctrl nor alt, and if the item pastes. "Close Tab" is the browser's own.

The question says in this order what is done, where, for how much and to whom:

    click “Send”, to ana@example.org. With “Subject”: “Lunch on Friday”, “Body”: “Noon is fine.”. Selected: “Ana Silva, Lunch on Friday”. Files shown there, which may go along: “Menu.pdf”
    click “Add to cart”, under “Red tulips”, for $12.50

For a switch or checkbox it says which way it goes, for a frame also the website around it, for a menu's item what has the cursor, for words in an address field that they are searched for. The nearest heading above a button says what it is about: what is bought, or which mail is deleted. A sum says what it is for, if a text beside it does: `for $2.50 (“Postage”)`. Then come what the app or the page says of it, what is filled in, ticked or not and chosen, what is selected, and what else may go along: files, addresses, names; what this call filled in and is out of sight now, and which fields couldn't be read. Where it isn't known what the step does, all of that is only `On the screen: …`. **The window's other buttons aren't told**, nor what it says of something else. What was judged, and what "always" is for, is more than the sentence says: all of the window.

Why it is asked comes right after that and before all that goes along, if something in it was recognised: “Click “Send”, to ana@example.org. It may send something. With …”. Those go by words, so most of them only say *may*. Three of them are for steps that stay `unclear`, by the button's name alone: “It may agree to something”, “It may attach a file”, “It may sign you in”. They change no rule. Where nothing was recognised nothing is said: two readers who saw "It isn't known what this does" on most questions, also for "Play video", said that people would stop reading it. The person sees what would be done, and the rule and the receipt still say `unclear`.

- **Whoever gets it is told, all of them**, and if nobody is named: “click “Reply all”, and it isn't shown to whom”. If they don't fit, it says how many there are and the first names, `to 60 people: ana@example.org, …`, and there is no "always".
- **Which button, to whom and for how much always fit.** What is filled in comes before what the window says.
- **A text over 200 characters is shortened, and said to be**: `…” (shortened)`. A sum in the part that was left out is still told.
- **What isn't told is counted**: "3 more in the window not told here: look there before you say yes". It also says if something beside the button couldn't be read: a picture, a text or a ticked box without a name.
- **Nothing an app writes can end a quote.** Quotation marks in it are shown as `"`, and ours are `“` and `”`.

### For this job, and always

A yes can hold for longer. Each is a rule in the same table, and the question carries the rule it would make.

**It is for a place, or for one button. Never for a whole kind of step**: that something sends is known by its words, and a wrong word must not become a wide rule. A person can write such a rule themselves.

- **Always** goes to whoever keeps the rules, and comes back with the next call. For an app or a website it is that place. Else it is one button, link, choice or menu item by its name, together with all that is filled in, chosen and selected around it: "Add" for one guest isn't "Add" for the next. For a button in a dialog or in a small window, as either may ask about it, that is also everything behind it: "Send" under "Send without a subject?" is for that mail, to that person. Each thing is kept with its role, its field or list, its value and its state, times of day too. The window's title and headings belong to it, every sum of money, and whatever else the question tells.
- **For this job** ends when the agent's job does. For a program whose job nobody can name it is "until it closes", and 12 hours from the yes at most ([Questions to the person](questions.md) §2). It is for a place too, or for one button that is `unclear` or `keep`, in a window of that name, **whatever is filled in**: "Add contact" asks once for ten contacts. The question says so wherever that yes can be given: "A yes for this job is one to this button also with other things filled in". It is never offered for a button that sends, deletes, pays, publishes, installs, shares, uploads or signs in. Nor for one in a dialog where something is filled in or chosen, if its name isn't known: Create makes what stands there, and with another name that is another thing. Save, OK and Apply are known, and keep it.

**Paying, ordering and subscribing offer neither: only once, or never.** So does every step with a sum of money in its question, whatever it is called. Whoever wants them without a question writes a rule for `pay`, or chooses Full.

**A file for a website is asked about each time at Ask**, also with `unclear: allow`: “Give the website the file “C:\…\taxes 2026.pdf” on shop.example.org”, the whole path of each file, and where a link leads instead of the link. It is asked before the system's window opens it, whether the button, Return or another key does that, and whoever wrote the path. If something else stands there once the person has said yes, they are asked again. What can't be told is asked as `unclear` too, with no "always": a double click, a key that nobody knows, a name without its folder, a file that isn't there, one on another computer, a shortcut, a name with a “%” in it, a path too long to show whole. The question doesn't name the window, which a page can call what it likes, and it is short, so that it fits a chat with a whole path in it. **Always** is then for every file right in that folder, not in a folder inside it, on that website: `exactly` is `{"folder":"C:\\…\\"}`. A "never" holds, and at Full it goes.

**No rule allows every file.** One that says `upload: allow`, or that is for a folder and every website, can be read and breaks nothing, and at Ask it doesn't cover the window for files. The question then says so, and so does the answer to the agent: “The `upload` rule covers no file: that takes one for a folder and website”. One that does is in `kept`: `{"what":"upload","answer":"allow","site":"shop.example.org","control":"Open","exactly":"{\"folder\":\"C:\\\\Photos\\\\\"}"}`, with the website by its whole name, the button of the window as `control`, and `exactly` as a text. “Always” makes it. The folder is the real one: links and short names are followed, and it is written as the disk has it. To "always" for a button of a page none of this applies, it has all that is around the button. Right before the press the files are looked at again, and if a link leads elsewhere by then the person is asked anew.

**The website is the one that asked for the file**, not the one whose tab is in front when it is opened: a page can bring another tab there. The platform tells (`FileWindow::page`). It is the page of the control that was pressed last, if nothing else was done since and the window came in time. How long such a window takes at the latest differs: 10 seconds on Windows, 20 on a Mac, where a browser's first one waits for a service of macOS. In that time before it came nothing may have been done on another page, nor by the person: on Windows in that browser, on a Mac in the browser window that the one for files hangs on. There a click or any key counts, as both let a page ask for a file, and the hands know only when the last one was. A page can also open its own on a key ([Google Drive](https://support.google.com/drive/answer/2563044) has Control+C and then U on a Mac, Alt+C and then U on Windows), and by the [HTML standard](https://html.spec.whatwg.org/multipage/interaction.html#activation-triggering-input-event) any key but Escape and the browser's own shortcuts can let it ask. If that window isn't the one with the page that was pressed, the page isn't known; if the app can't say which window it is, the whole browser counts. So a person who works in one window doesn't stop an upload in another. A link that they open in a new window with a Command-click counts for the window they clicked in, and not for the new one before it has the keyboard. The page itself has 5 seconds less: browsers let a page ask for 5 seconds after it was clicked, so one that waits until the last moment would else get another's window. If `choose` pressed a page's button and no window came, the next one is no other page's, however late it is (`Hands::awaits`). It isn't known either if two such windows came at once. After the start of thirdhand what the person did right before counts too, as nobody knows in which app. A key for music (next, previous, stop, play) counts for every browser where Windows tells it to us as a key, as a page behind can get it, and a browser may take it for a press in that page. Where it doesn't, and with the same buttons in the system's own panel, which are a click in another app, nothing counts: that is a known limit. A window keeps its page as long as it exists. Where that can't be told, the question says so, and there is no "always".

**The page goes elsewhere while its window is open.** Open is then still asked as for the page that asked for the file, so nobody says yes to another website, and the new page gets nothing. Measured in Chrome and Edge on Windows (`app/windows/suite/web/away.py`): with another page of the same website and with another website the window stays, Open is pressed in it, and the new page has no file. The answer is “SENT, NOT CONFIRMED” and names the file with the website that asked for it. On the Mac it isn't measured yet. If a new page ever gets it, Open has to look where the page is, as `choose` does.

**An agent that may use only some websites** sees of that window the field for the name and the buttons that open and refuse, if the page that asked is one that it may use. Not the files and folders in it, not the line with the folder, not what is suggested below the field, and of the field's text only what it typed there itself, to the letter: the rest is the person's or another agent's. Where the page is another or can't be told, it sees nothing of the window. What it does in there is on that website only for this field and these buttons. A key that reaches the list, where Delete would delete a file, is on a website that can't be told. Where the window takes no path (the Mac), only what is known to open no file goes there, at Full too: the arrows, Tab, Escape, Page Up and Page Down, Home and End; a letter, a digit and Space in the list or the field for searching; Backspace and Delete in that field. Every other key, a menu item, and a double click in that window are refused, and nobody is asked: which file it would give, and to which website, could be told to no one. The button that opens and `choose` do that. Where the cursor is in a page, the platform looks once more for such a window right before the key is sent.

**Looking through a person's files takes one question for each window**, where the platform says that a press on a row only selects (`FileWindow::rows` and `folders`; the Mac, not Windows). Only in a window that a page's own button brought up. A file that shows in the folder it opened in is selected without a question: its name is on the screen already. The first step out of that folder, to a place or a plain folder, asks “Look through your files to find one for the page on shop.example.org”, since the agent then reads what is in there. A yes is for that agent and that window until it closes, and isn't kept. After a no the window stays open, and the agent hears to ask the person to choose the file themselves. So a file three folders deep takes two questions, the second with its whole path. A package, a link, a window that folders are chosen in, a step the agent calls risky: all asked as before, and a "never" for `upload` holds for the rows too.

The platform tells which window that is by the system's own marks, never by what it is called, and which files its button would open (`View::file_windows`). Windows and the Mac do. A Mac's window has no field for a path: `FileWindow::field` is nothing there, an agent with some websites sees its two buttons alone, and a file on another computer or an alias can't be told.

**`choose` with a whole path is all of it in one step**: the page's button, the file and the button that opens, in a browser. The question is the same one, once. After a no the window that this brought is closed again. In one that a `click` opened, `choose` on the button that opens takes a file too, and leaves it open after a no. If a window for files is open already, the page's button isn't pressed, and a window that comes for another page, or for one that can't be told, gets no path. If the person chooses another file in between, nothing is opened, at Full too. On a Mac the window has no field for a path, so it is brought to the file: a write to its button is one go at that, which selects the next folder on the way or a place in the sidebar, and opens nothing. It has 20 s. If nothing leads there, or its files are shown as icons, `choose` says so and to ask the person. For that the path is the one with links followed, which the agent never hears; one that can't be looked up goes as the agent gave it, and then a link on the way ends it. A window of which nobody knows which page asked for it is brought nowhere. If no window comes, `choose` says so and that its button may be pressed again, and no step after it is done. Only `choose` can say that. After a `click` on such a button the engine doesn't know that it was one for files: the receipt says that nothing visible changed, and the next step is judged by itself, by the page as it is then. So use `choose` for files. While a window for files is open that is of a website the agent may not use, or of one that can't be told, `choose` says only that it can't be used now, and if one comes after its press, only that what came of it can't be told.

**One question for the button and the file.** It comes before anything is pressed: “Click “Attach file” on shop.example.org, and give the website the file “/…/proof.txt””, with the whole path that a link leads to. For that the platform looks the file up first (`Hands::attaches`): its real path, and the number that its disk has for it. It goes to no other computer for that. It is asked on a thread of its own with half a second of time. The number says that it is the same file, and never that the same is in it: whoever writes into it meanwhile changes what goes.

- Only a button gets it that would be asked about by itself, as one that may send, may upload, or of which nobody knows what it does, and whose name has no deed, no answer and no sum: “Submit”, “Send”, “Pay and upload” and “Yes” have a question of their own, and the file has its own after it. So it is where the file can't be told: it isn't there, it is a folder, its disk doesn't answer in time. If a rule allows one of the two already, only the other is asked about, and a rule for the folder counts there whatever its button is called. The button in the window is known by then, and is compared as always.
- It has yes and no alone. No rule can say both, and one for the folder would leave the button to be asked about by itself, without the file's name.
- A “never” for `upload` refuses before anything is pressed. One for the button of the window by its name, or for one folder, counts only once that window is there: then nothing is opened.
- A yes is for one press of the button that opens, in the window that came of this very press, for that page, that path and that number. If the file was exchanged since, nothing is opened, and the answer says that it changed. Programs that save by exchanging the file do that too.
- After a no before anything is pressed the answer is the same whether the question named the file or not, and doesn't say which. After a no to the file alone it says that the page's button was pressed, that no file went, and what became of the window. No answer of `choose` has the path that a link leads to: it is always the one the agent gave.
- If nothing is opened after the page's button was pressed, the answer says that it was pressed, that no file went, and whether the window is closed, still open or can still be open. That is told by a look, and never from memory. The window is closed again by its own button, for which nobody is asked as it only takes back what our press brought, unless the person is in that app or has chosen something else there. If that button works only in front, it is left alone: the app doesn't come forward for it. After a stop nothing more is done, so then the window stays.
- Where such a window stays open after it was brought to a folder, no agent is told what it shows: neither files nor folders nor where it is, only the buttons that open and refuse, and one row without a name. A click on that row asks the person whether this agent may look through their files, and after a yes the window is told to it. No stop ends the withholding, and a stop ends the yes. It goes by the window itself, so a look in which the platform doesn't know it for a window for files, or doesn't find its button, tells nothing of it either. It ends with a look that shows that the window is gone. After a look that was cut (`View::cut`) without it, no dialog of that app is told until a look shows none. So a platform tells a dialog that it couldn't read whole as the same control as before, or says that the look was cut. An agent that may give a website any file without a question is told all.

**What is in such a window isn't the agent's to change.** A field there can be a file's own name, which writing renames, and a menu there renames files or puts them into the Trash. The platform tells what isn't used from here, and why (`View::withheld`): it lists what is known to be safe and withholds all else, so a control that nobody knows is withheld too. No rule allows it, `full` neither, and nobody is asked. Escape goes there all the same: it closes the window. An agent that may be on some websites only hears just that it can't be used now. A key goes to whatever has the cursor by then, so the hands look at that once more, right before each key and each menu item.

Neither is offered where one rule couldn't say it: where two things have to be allowed at once, what the agent itself called risky, a website that can't be told. For a button also where something else in the window has the same name, or the window couldn't be read whole.

"Always" isn't either:

- where the question itself says that it doesn't tell all: something was only counted, shortened, or a picture, somebody it goes to isn't shown, or something chosen has no name;
- for a button that confirms something ("Confirm booking", "Yes, confirm", "Buchung bestätigen"), wherever the word stands in its name and by whatever way it is reached, and for every button but a plain no in a dialog or small window that says "Confirm your booking", whatever the button is called. On a page a heading that says so, or a line close to the button, counts for every button, and any line at all for "OK" and its like, also one outside the dialog that the button is in. What it confirms can be something else each time. That alone doesn't make it paying;
- where a question doesn't say what it is about: any button under "Are you sure?" or "Delete this message?", and in a dialog also under a sentence that asks nothing ("This will move all messages."). The question itself has to have a file, an address or words in quotes ("Delete “Lunch”?"), or it is told who gets it or which row is selected behind it. What else stands there says it for no question: "It moves to “Trash”", a ticked "Don't ask again", a word that has to be typed;
- where a button outside any question deletes, sends, shares or publishes, and neither a file, a heading, a selected row nor anything filled in says what;
- for a page that is no website's, or one with a port (`example.com:80`, `example.com:8080`), unless it is on this computer (`localhost`): a rule with a port holds without encryption too, and then anyone on the way can be that website;
- where the window has a password field, or a field that is named like a card or account number, a code, a key or a token, though it shows what is in it: a rule is stored and shown in a list. A field without a name goes by the words right before it. Nor where the text for the button is longer than 1,000 characters. It is never cut to fit.

Where there is no "always", the question carries why (`each_time`), and in a chat it is said as far as there is room: “No “Always”: it is about money.”

**Never** can be kept wherever a rule can say it, also where "always" can't: for a place, or for one button by its name, whatever stands around it.

A sum of money anywhere in the question needs `pay` as well, whatever the step is called and whatever a yes was kept for. A step that was sent has used up a rule that counts, whatever became of it. So has one that broke off because thirdhand itself failed, since it may have been done. If it can't be told which rules counted, `used` is left out of the answer and is never empty instead: empty says that none did. A rule is known by where it came from and its id, so one of this computer's own with the same id as one that was sent isn't told of.

### The log

Every step is written down with the rules that let it through or stopped it: those of a level, those that came with the call by their `id`, and `person` or `job` for a yes. So is every website that was read. What came with the call is counted and goes back to whoever keeps it. It is counted by `id` alone, so whoever sends the rules gives each its own, over all layers and what is kept. Of two with one `id` nobody can say which one counted. Here they stay two rules, and neither uses up the other.

[How the guard was tested](guard.md) has the numbers and what it can't do.

## 7. Who is in front

thirdhand always knows which app is in front, since when, who brought it there and which app is the person's. It doesn't find out when it needs to. Each computer has one record (`FrontRecord` in the engine), kept from what the system reports. No app is ever asked, so one that hangs can neither hold things up nor be taken for the person's.

| Who brought it | When |
|---|---|
| us | we asked for this app, or for the person's to come back, or we did something to this app from behind. With the permit |
| the person | they called an app within the second before, by a click, by keys that switch apps or in a launcher. What counts is told below |
| the app itself | nobody had called one |
| not known | it was there when we first looked, or looked again |

No system says who it was, so only the first is certain. Nothing that needs the person's leave rests on the second.

- **It says what the system said, never what we hope for.** Asking for the front to go back doesn't change the record. The system's report does.
- **An app we borrow the front for isn't the person's**, however late its report comes: up to 750 ms after we gave the front back, it is still our doing. That is half a second for the app, and what the report can be late: the worst that was measured is 183 ms.
- **Asking an app to come forward can't be taken back.** One that hangs does it when it wakes, long after we gave up. That is still our doing, and it goes back at once, even if the person was typing or another app was borrowed since. It may also come by itself first and only then do what it was asked, so coming once doesn't end this. It ends 750 ms after the app has answered anything again, or a minute after we gave up. If the person themselves goes to that app before then, it goes back once.
- **If it comes forward again later** by itself, it goes back once. One that was asked and hasn't answered since goes back each time, for that minute. If the person called that app just before, it is theirs.
- **An app that comes forward because of something we did from behind** goes back as well: up to 750 ms after it, or 3 s after the app was started or a file opened. Not if the person called that app in that time, by the rules below.
- **If the person goes to another app meanwhile**, that one gets the front. If they then come back to the app we borrowed it for, it is theirs. One click is for one app: what they did before the last change isn't counted again.
- **If the person goes on in an app that came by our doing** and hasn't gone back yet, it is theirs. The platform says so, since no app comes forward then and the system reports nothing. It counts only what they can have meant for that app: a click made once they could see it there, or a key after a pause. Whoever was typing as it came goes on for a few keys, and those were meant for their own app. While we have the front lent, nothing they touch makes the app theirs.
- **While the system itself asks the person something**, no app is in front, and nothing is borrowed or opened. Whose the front is stays known. Once they have answered, the app that was there before is what it was, whatever they pressed.
- **If the app we borrowed the front for ends**, the app that the system puts in its place isn't the person's, and the person's comes back. An app that ended a while ago isn't in front: what comes then is no replacement, and a program the person starts keeps the front.
- **No report is relied on alone.** For as long as an app's coming forward counts as our doing, a platform whose system may leave a report out also looks for itself, every 10 to 20 ms. What it finds goes into the record like a report.
- **While the person has one of the system's own surfaces open**, such as the start menu, the taskbar or a list of windows, giving back waits until they are done. The receipt may then say that the front couldn't be given back, though nothing is wrong.
- **What isn't known counts as the person's.** After the start, sleep, a locked screen or a change of desktop, nothing is known until the system has been read afresh. Until then the front isn't borrowed, since it couldn't be given back; a step that needs it waits up to 10 seconds and then fails, saying so.

**When the person has called an app.** The platform works it out for each app that comes forward and tells it to the record (`came`): how long ago the person last did something that calls this app. It counts for a second. Each thing they did in that time is judged by itself. The latest one that calls counts, and one that doesn't call takes nothing away from it: a click on the app in the dock and then a letter is a call.

| What they did | Does it call this app? |
|---|---|
| a click where apps are chosen: the taskbar or dock, the start menu, a list of windows, a result in a launcher; on the Mac also the Apple menu and the items at the right of the menu bar | yes |
| keys that switch apps, or a key that chooses in a launcher | yes |
| a click in one of the app's own windows | yes, if that window had been on top at that point for the 0.4 s before the click. Otherwise nobody can have aimed at it, and the click counts for what lay there before. Without a look from before the click it calls only as told below |
| a click in another app's window | only if it came after our last action in this app, since it may have been a link, and not for an app that comes within 750 ms of that action (`SETTLES`), or within 3 s if we started the app or opened a file in it (`STARTS`). But see the second click, below |
| a click in the menus of the app they are in, or somewhere in the Mac's menu bar where the platform can't tell whose that is | the same as a click in another app's window |
| a click on thirdhand's own question, or on Stop | never |
| any other key, also with Command | never. A platform that can't tell what a key was leaves it out |
| a click, and the platform can't tell where it went | yes, except in the menu bar, as above. A window that came up under the pointer isn't this: there the row on the app's own windows holds |

The record can still send an app back that the person has called: one that was asked to come forward and hasn't answered since goes back once more.

**A click in one of the app's own windows, without a look from before it.** If no agent did anything in this app in the last 10 s, counted from the end of it, and nothing we asked of it is still outstanding (it was asked to come forward and hasn't answered since, or it is still starting), such a click calls it. Otherwise it doesn't. A look that failed or came late is none. A look that says the window came up less than 0.4 s before still counts. The 10 s are chosen, not measured.

**Our last action in an app** is the last thing told to the record by `borrowing` or `behind`, whichever agent it was for, or giving the front back from it. It counts from its end, and so do the 750 ms and the 3 s. The engine doesn't tell that end, so the platform notes it itself: when the action is over, or when the system says that the front is back. A click made while we were still at it, or while the front was lent, came before it.

**The second click.** If the app was sent back after a click in another app's window, clicking there again calls it. For that all of this has to be so:

- it is in the same window, and no more than 40 points from the first click, measured from that window's corner. The 40 are chosen, not measured;
- it comes within 10 s of the first, and after the app had gone back;
- it is their very next click;
- the first was the only one at that place in the 10 s before it. Someone who pages on with "Next" clicks there again and again, and means no app.

A double click is one click. The platform remembers that click, its window and its place; the record knows nothing of it.

**A launcher or a switcher** calls the app that comes once it has closed, also where the platform hears no keys. While it is up it calls nothing: the person may be in the middle of a word in it. `came` is told the time since it closed, so that one choice isn't counted for two apps. A platform that hears the keys goes by those alone, since they tell Return from Escape.

These stay wrong, and are known:

- a link clicked just before an action of ours in the app that it opens, or within the 750 ms or the 3 s after it: the app goes back once. The second click brings it, and the link has been opened twice;
- a link whose app takes longer than a second to come, if an agent had borrowed the front for that app earlier: the click is too old by then, so it looks as if the app came by itself;
- "Next" clicked twice in one place, with our app coming by our doing both times: it stays in front after the second, and a third click may land in it;
- a launcher that was closed without choosing, by Escape or a click beside it, where no keys are heard: an app of ours that comes in the second after stays in front, with their keyboard;
- another app chosen in a launcher or clicked in the dock, and ours comes before it by our doing: ours is taken for theirs. The one they chose ends in front all the same, but if ours comes once more after that, it isn't sent back;
- a platform that can tell only whose window lies at a point, and not which, takes a click on a new dialog of an app that was there already for a call;
- a platform that knows only the last click can't tell what came before it: a click on the app in the dock and then one in their own window is no call there.

A platform's tests hold at least these:

- a link in their own window, long after we gave the front back: the app stays;
- a click in their own window, then our action, then the app comes: it goes back. The same after a start from behind, and with a click during our action;
- a click in their own window right after our action, and the app comes within the 750 ms: it goes back;
- the same with a click on the app itself: it stays. A click on the app in the dock and then a letter: it stays;
- Stop clicked as the app comes: it goes back;
- a window of the app that came up under the pointer less than 0.4 s before the click: it goes back;
- with no look from before the click: an app that hung, wakes after 20 s under the pointer and is clicked goes back; one that was borrowed for 15 s ago and is clicked stays;
- a link clicked twice, 2 s apart, each time with our action less than 750 ms before the click, or between the click and the app: it goes back, then stays. With a click elsewhere in between, or as one double click: it goes back;
- five clicks in one place, a second apart, with our app coming at each from the third on, and our action less than 750 ms before that click or right after it: it always goes back;
- a launcher that is still up as our app comes: it goes back. Another app chosen in it, and ours comes first by our doing: the other one ends in front.

The front is borrowed when the person's hands have been still for a second: no key, no button, no scrolling and no movement of the pointer. If they aren't in 10 seconds, the step isn't done and says so.

An app is started, or a file opened, after the same second: it can come in front though it is asked not to. There, if they aren't still in 10 seconds, the next pause of 350 ms will do, and the answer says so: a key or two of theirs may be lost, and they have the front back. Only without any such pause in another 10 seconds it isn't opened. Between two keys people take 239 ms on average, and one person's average differs from another's by 112 ([136 million keystrokes](https://userinterfaces.aalto.fi/136Mkeystrokes/resources/chi-18-analysis.pdf)), so 350 is longer than most take while they type.

Borrowing takes 250 ms at most, of which the last 80 are kept for giving back. If the system hasn't reported within 100 ms that the front is back, it is read afresh and asked once more. As long as it hasn't reported that our app came forward, what it says is from before that, and doesn't count. If that doesn't help within another 300 ms, some 600 ms after the borrowing began at the latest, the step's receipt says `The front couldn't be given back: a window of the app may still be in front of the person's.` If our app was asked and the system never said that it came forward, it says that instead: `The app was asked to come forward, and the system didn't say that it did.` An app can refuse to, and then the front was the person's all along; or the report is late, and then the app goes back as soon as it is there. After the first of the two the call ends: nothing more is done in the app but closing a list that the call itself opened, and the next step says `This wasn't done, because a window of the app may still be in front of the person's.` They may be looking at it by now. The log has the same for every borrowing: the permit, whose app it was, how long, and which of the three it was.

**A key of the person's can go to the app while something of ours has the keyboard.** They were still for a second before, but may begin again just then. The platform says so, by `KeyWent` and never by which key, for every borrowing, for an app that came by a step from behind until it is gone, and for a list that takes the keyboard as it opens. When in doubt it says so, hence "may". It says so as soon as it knows, also while the front is still lent. On the Mac it says so always before it says that the app has ended; on Windows it can say that first, and tells the key in the next answer. The engine listens for it right before each action and each reading of a menu, and for 20 ms after the front is back or such a list is closed. Then:

- **Nothing more is done in that app until an answer has told it**, but closing a list that the call itself opened. The step says `This wasn't done, because of the person's key that is told below.`, and the ones after it aren't run. One that is known only after a call has ended stops the next call in that app before its first step.
- **The answer says it once, below the receipts**, however long it is: `In step 2: A key of the person's came while the app had the keyboard, and may have typed or pressed something there. Check the window, and tell them.` The key's own time says which step that was, also if it is known only later. One from before the first step is told without a number. `look` tells it too and goes on, and so does an answer that is an error. An answer to a call that was cancelled doesn't, since nobody may read it: it stays for the next.
- **`confirmed` stays only where the window proves just what was asked**: this text in this field, this box ticked. From that step on, a button, a menu's item or keys that are confirmed because the window changed, and an option that was chosen, are `sent`: what is seen can come from the person's key.

The 20 ms are enough unless the computer is overloaded. Measured on Windows, 300 keys at a time: with free cores every key was known within 7 ms. With every core busy, up to 128 of 300 on Server 2025 took longer than 20 ms, and the last came after 63. Such a key stops the next step or the next call.

Two copies of an app can be worked in at once. A key that went to one also stops the other's call, if it is known by then, and both answers may tell it.

If nobody asks about that app again, nobody hears of a key that is known only after the last answer. In an app that is the person's own nothing is said while they have the window with the keyboard: their keys go there anyway. A platform that doesn't tell `KeyWent` yet leaves the agent without all this.

**In a browser a key goes only into the tab the agent used.** On Windows it has to be told which tab is up. A browser's window without tabs tells none and gets no key at all: one that fills the screen, a web app that was installed, a small window that a page opened to sign in. Nor does Chrome while its find bar is open, so then no key goes there either. Clicking by name and typing into a field work there.

**While the person has another window of the app in front, on Windows** no key goes to the app, and of the menu items only those for which `Permit::beside_cursor()` holds: Refresh goes, Cut and Paste don't. Nothing comes forward for them, and it doesn't matter to them where the cursor is. A new window of the app that comes in front and in which the agent used nothing gets no key if the person touched anything, in any app, since the agent's last step began: they can have opened it from another app, as with a file or an address for a mail. One that the agent's own key opened gets the next.

**A key of ours can go astray**: another window comes in front in the very moment it goes. A platform that can tell says `KeyAstray` then, before the action answers. Windows looks right after the key and again 20 ms later, and goes by what the system reported of the front in between, so it also tells of a window that is gone again by then. That nothing is said never means that the key arrived: the app may take it later than that, and a report can come late. That it is said doesn't mean that the key is lost either: it may have arrived all the same. The answer tells it once, below the receipts, and doesn't say of which step: `Another window came in front just as a key was sent, and may have got it. Look at what it did there, and tell the person.` If nobody reads that answer, the next one about the app tells it. No step is held up by it: each is judged by the window as it is then.

**The person can be in the same app, in another window of it.** Bringing the app forward changes nothing then, and it is a window that is borrowed for. The platform knows which one they had. It says `Asked` in the record before it asks for the agent's window, `Ours` once the system says that it is there, and `Theirs` once the system says so of theirs again, or they chose the agent's themselves. If reports may have been missed, as after a change of desktop, sleep or a locked screen, a window that was lent is `Asked` again: nobody can tell. So the platform says it afresh after each report of an app in which a window was lent, also when the person has been in another app meanwhile, since the agent's window can still be the one on top. Until it is `Theirs`, nothing is taken for given back: it is asked once more, the receipt says so, the call ends, and no agent gets the front. A window that comes later goes back like an app that does. The platform also ends an `Asked`: as soon as it can tell, when that window closes, and after a minute at the latest: until then no agent gets the front in any app, since the window could still take the person's keyboard, and a step that needs it says so: `… may still be in front of the person's: its app isn't answering, or the system doesn't say where it is.` A platform whose windows never need this leaves it at `Theirs`.

**One process works for several agents.** Each permit says whose it is, by a number: the same for one agent from one job to the next, if a client that speaks for the person names both it and its machine, and the same for one connection of any other program, also where no date is known. An agent and a connection never have the same one. If neither is known it is another each time. What one agent used is never taken for another's.

**What may go to a window in which the agent has used nothing yet.** Any other key without a control, and any other menu item, waits until the agent has used something there: a platform refuses it, and says that something in the window has to be used first. These may go first:

- the keys Ctrl or Cmd with S, Shift and S, P, F, O or N. In a mail program not F and O, which can forward or open the mail that is selected, and in a file manager not O. A key is judged as a key, whatever menu item it stands for;
- a menu item, unless a part of its path is a menu for the cursor or for what is selected (Edit, Insert, Format, Table, Cells, Data, Arrange, Layer, Object, Image, Style, Text, Selection, Sort, Services), begins with "Undo", is Replace All, closes a window or a tab, or can't be read. In a mail program and a file manager only what is in the menus View, Go and Window, and New, New Message, New Mail, New Folder, New Window and New Tab.

For these `Permit::first()` gives the moment at which the read began that the agent was shown last, in any answer about that app. What the engine reads between the steps is no such look. The platform answers for the rest, right before it goes: it is the very window that the agent was shown then, with the same title and tab, and the person hasn't used it since. If either can't be told, it is refused, and so it is after the agent closed a window or a tab in the app, until it has used something there again: nobody chose what came up then. What the person did there before that look doesn't count, since the agent has seen what came of it, but for the last 2 s before it: a look in the middle of a word is no leave to go on in it. Where the agent has used something in that window `first()` gives nothing, and the platform's ordinary rule holds alone. On a system that has a Cmd key it refuses these with Ctrl, which means something else there. It isn't a use of the window: the next key needs one, also in a dialog that this one opened.

To save there keeps what the person did, so it is asked about first, unless the agent may do everything: `press Cmd+S, though this agent has used nothing there yet: it saves what you did`. There is no "always" for it. The key counts whatever its item is called.

Known limits: Edit, Insert and Format are known in every language that the guard has for them, and the names of the other menus in English alone. An item chosen by its name that saves under one that nobody knows is asked about as unknown, and can be allowed for always. At Full an item that acts on what is selected goes if nobody knows its name for one that does. A save at Full keeps the person's own changes too.

**What only takes the keyboard for a moment is done from behind.** The platform answers `NeedsPause`, as for a list of options that takes the keyboard while it opens. Then the same rule for the front holds, the person's hands have to be still as for a borrowing, and what is done is judged again. Nothing is borrowed and nothing given back. It is never the answer to closing a list, which would have the keyboard while the engine waits. The permit then says since when they were known to be still, and if they have done anything since, nothing is done.

**An app may say only in front where its cursor is.** From behind the platform then gives no `focus`, and answers `NeedsFront` to a key without a control. If it says instead that the cursor is somewhere it can't show, it has to have seen that in front. In front the key is judged by what really has the cursor, before it is pressed: a password field refuses it, and a rule for that button counts. If that has to be asked, the front goes back first, the question names what has the cursor if the key would use it, and the step is then done in front. A key that puts in text is never asked about before that: nobody could say yet where it goes. If the cursor is somewhere else by then, the person is asked once more, or nothing is done.

**No text goes where nobody can tell what has the cursor.** That holds for the keys that put in text or take some out: a letter, a digit or any other character, also with Alt or AltGr, Space, Backspace, Delete, and Ctrl or Cmd with V, Y or X, whatever menu item they stand beside. It holds too for a menu item or a button that is called Paste. Where no `focus` is given they are done in front, though some would work from behind. A key is offered to the platform from behind first: if it may not go to that window at all, the platform refuses it there, and the front isn't taken for nothing. If it may, the answer to a key for text without a control is always `NeedsFront`, never `Changed`, also if the app has come forward by itself by then: in front the engine finds out what has the cursor, and offers the key again with it. There the engine waits for the app to name a control, as long as the time in front allows: some name their window first and the control a moment later. If it doesn't, the step is refused and names the way out: a click on the control first, or a menu item for it. All other keys still go, such as Ctrl+S, and any other menu item goes on from behind.

An app that names only its window, or a page as a whole, counts as one that doesn't say: it can have a password field in it that nobody sees. The price is plain. With nothing chosen, shortcuts of a single letter don't work, and neither do Delete or pasting files into a window where nothing has the cursor. An app that draws everything itself gets no text by key at all: there only a menu item works, and the refusal says so. A sign that makes it safe for one app or toolkit can lift this later, if it is measured.

**Return where nobody says what has the cursor** may send something that isn't shown, whatever the window's own button does. So it is judged as sending in a messenger, and elsewhere as something that nobody knows; the button counts beside that.

So `focus` is the control that has the cursor, or the window or dialog if the app names no other, or nothing if it doesn't say. From behind, a platform names the window only if that is known to be the last word, and otherwise gives nothing: a window that is named is refused at once, and for nothing the engine waits in front. The platform never sends a key for text without a control. It may count more keys as putting in text than the engine does, such as Ctrl with K or D on a Mac, and refuses those itself in the same way, where no control is named and also in a password field: the engine doesn't know which system it is on. A platform that knows that the cursor is somewhere it can't show says so, by an `Id` that no control has, and never leaves it out.

**On which website the cursor is** is seen in front as well. If that is another one than the page in the window, the key isn't sent, whoever would allow it there, and the answer names another way. The price: in a browser that says only in front where its cursor is, no key works in a frame from another website, also right after a click there. `type` does, and so do clicks.

Known limits: Tab and the arrows go where nobody says what has the cursor, and so does Return at Full, unless it presses a button that pastes. `open` on such a button still goes there. A menu item that puts in text under another name, such as Insert > Date, isn't known for one. From behind it goes wherever the cursor is, also where the app doesn't say. It types only what the app itself puts there.

**The time in front can be too short.** If the app doesn't answer in it, the step says `There wasn't enough time in front; nothing was done. Try once more. If that fails too, the window probably has too much in it to be read in that time: use one with less in it, such as a smaller web page, or ask the person to do it.`, and not that the app hangs. That has to be true: a platform answers `Hung` only if nothing was sent to the app but the wish that it come forward, and otherwise `Silent`, or says in its own words what may have happened.

The app in front may not be the one with the keyboard: a panel can have the keys while another app is in front. The record says nothing about the keyboard, and no system reports it. So the platform asks who has the keyboard just before it sends keys. If that is another app, or the system can't say, no keys are sent.

**The button of a window for files can have to be in front once.** Safari's stays disabled until its app was in front with the file chosen, and then works from behind. The platform says so by `asleep`, and the engine lends the front once and presses the button from behind afterwards. It does so only if the record of the front says that it came back by our doing and that nothing happened to it since: the person may have been there, however short, and have chosen something else. What they do between that last look and the press is seen only by the platform's own look, as with every step from behind. Where the person is in that app already, there is nothing to lend: nothing is pressed or asked, and the step says to ask them to press it.

**What an agent can't give from a window for files** the platform tells by `withheld`, with the reason: nobody is asked about it, no front is lent for it, and the step says that the person has to do it. Only an agent that may read every page hears the reason. Any other hears that it can't be used now. On a Mac that is a file in "icon view", since macOS doesn't tell which file an icon is, and a whole folder in Safari, whose button stays disabled from behind: the front is lent only for files that are known. Chrome's button works from behind, so there a page that wants a whole folder can be given one, and the person is asked each time, as for anything that can't be told.

**No global input, except the zero move, for this one purpose.** On Windows an app that was just in front, was clicked in, or was started since the person last touched anything, may come forward by itself until their next key or click, and a browser does so when its page is given the keyboard. What the person types next would go into the page. To take that right back, thirdhand sends the mouse a move by nothing: no key, no button, no distance. It does that right before something is done in such an app: a step, opening a menu to read it, or putting back a minimised window. It does so only if the person touched the computer in the last 30 seconds and is in another app. It never counts as the person's touch, and the screen locks at most 30 seconds later for it. If all of thirdhand is ended at once in the middle of a step, no window keeps a mark of it: only an app that was just lent the front keeps that, and a browser window that was just being put back may fold without its animation from then on. With nobody there no such move is made, as it would keep the screen on. There Windows is asked to let no app come forward for 0.6 seconds from each step, which it refuses if another program gave the last input; the same goes for an app that was started since they last touched anything. Their first key or click ends that, and a program they start then comes up as ever, also if thirdhand was ended in the middle of a step. Any other global input stays forbidden. Keys to an app that is confirmed to be in front, and a click of the person's own that is passed on to their window, are not that: they go where they belong.

Measured in one run on a hosted Mac (macOS 26): the report comes after 5 ms, at most 11 (39 changes). An app that hung took the front about 1.4 s after it was asked, 8 times of 8, though the call had given up after 0.3 s. Later runs: giving back took 20 to 70 ms on macOS and up to 40 on Windows, once 299; the report was once 183 ms late. A file opened in TextEdit brought it forward after 330 to 780 ms, 12 times of 12. The half second, the 3 seconds, the second, the minute, the 80, the 100 and the 300 ms are chosen by that.
