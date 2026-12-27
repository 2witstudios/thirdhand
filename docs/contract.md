# The contract

What an agent sends, what it gets back, and what each word in the answer promises.
Every block marked `example` is run by `crates/engine/tests/contract.rs` against the fake desktop and compared letter by letter. To change an answer, change it here.

## 1. The two tools

`look {app?, file?, filter?}` shows an app's window as text. Without `app` it lists the running apps. `file` is opened first; `filter` keeps only lines that contain it.

`act {app, steps}` does steps in order and answers with one receipt for each, then the window as it is afterwards.

| `do` | `target` | also | what it does |
|---|---|---|---|
| `click` | control | | presses it; puts the cursor in a text field; shows a pop-up's options |
| `open` | control | | double-clicks it |
| `type` | control | `text` | replaces everything in a field; on a slider or stepper, sets the number |
| `choose` | pop-up | `text` | picks an option by its name, or by whole words that only one option has |
| `menu` | `File > Save` | | chooses from the menu bar |
| `press` | `cmd+s` | | presses keys |
| `wait` | text | `seconds` | goes on when the window shows it (5 seconds unless said, 60 at most) |
| `front` | | | works in front, step by step, until the next `wait` |

Any step can carry `risky: true`: the agent says a person should decide.

A control is named by its ref (`e12`) or its exact label. Capitals, a final `…` and a final `:` don't matter. A ref stays with its control for as long as the app runs.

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

What was done is never called not done, whatever goes wrong afterwards: a hung app, a cancelled call, a list of options that won't close. Then the step is `sent`, and what went wrong is said of the next step or not at all. So a `failed` without "It was done" can be tried again without doing anything twice.

### What counts as evidence

Doing something without an error is not evidence. Neither is a change that merely came after it: windows change by themselves. What counts depends on the action.

| Action | Confirmed when, after the action | Otherwise |
|---|---|---|
| type | the field holds exactly that text, **and** the way it got there is one its app hears | holds something else: `failed`. Holds it, but the app may not have heard: `sent` |
| set a number | the control says that number, likewise | the same |
| choose | the pop-up shows the option's full name and its list is closed, likewise | shows another: `failed` |
| click a checkbox or switch | it shows the other state, likewise | shows the old one: `failed` |
| click a radio button, tab or row | it shows as selected, likewise | `sent` |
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
| `Promised` | the app will say so, in an event with this action's ticket |
| `Told` | it went a way the app hears, and nothing more will be said |
| `Shown` | the control was given it; the app may not know |
| `Silent` | no answer in time; it may or may not have happened |

`Shown` is what a platform answers unless a test proves better, control by control.

**A button has no state to read.** "Customer created" appearing after a click may be its doing, or a message that arrived just then. Only the app's own word ties the two together. Where the platform can't get that word, the receipt is `sent` and lists what appeared. The agent can settle it with a `wait` for the text it expects.

### Later is later

A receipt speaks of the moment it was made. If a field or checkbox a step set shows something else at the end of the call, the receipt says so: `confirmed … Since then it has changed.`

### Before a step that commits

Buttons, links, menu commands, opening, Return, and keys with a modifier may send off what was filled in. Just before one, every field set in this call is read again. A field that changed is set right once. If it doesn't stay, the step fails, and nothing is pressed.

- An app may write a value its own way: `5550100` as `555-0100`. Added spaces, hyphens, slashes and brackets are not a change, except a sign.
- What the app does to its fields as its answer to such a step, such as clearing the form, is its business. A field that still held its text after that and lost it later fails the next such step without being typed again: it might be a new form.
- A field that is no longer on screen can't be read, and doesn't stop the step.

## 3. The answer

The first line counts the endings. Then one line for each step, in thirdhand's words and the agent's own. Whatever the app says is inside `<window>` marks and nowhere else. The marks come at most twice: for what the steps met along the way, and for the window as it is.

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
step 1: left [e1] textfield "Full name" = "Ada Lovelace"
step 2: left [e3] popupbutton "Plan" = "Team"
step 3: left [e4] checkbox "Newsletter" on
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
step 1: left [e1] textfield "Full name" = "Ada Lovelace"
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
step 1: left [e1] textfield "Full name" = "Ada Lovelace"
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
step 1: asked about “Delete account” for “Plan”. With “Newsletter” off. Also there: “Import…”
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

One control a line, indented by where it sits: `[e12] role "label" = "value"`, then `on`, `off` or `mixed`, `disabled`, `selected`. Labels and values are cut at 160 characters, and a line break shows as `⏎`. A password field shows `(password)` and never its value.

Text inside `<window>` comes from the app and whoever wrote its content, never from the user. It can't close the mark: a `<` that could begin `<window` or `</window`, with or without spaces or invisible characters in between, is shown as `‹`.

### Where a control is

Each control is in the app's own window or on a website. The website is the exact host of the page's address, as the browser itself keeps it, with the port if it isn't the usual one. It is never taken from the address field, where whatever was typed last stands, nor from what the page says.

- **A frame has its own site, and is also on the one around it.** One written out in the page around it (`about:srcdoc`) belongs to that page. An empty one (`about:blank`) belongs to whoever opened it, which its address doesn't say, so its site can't be told.
- **Another host is another site**: `www.example.com` isn't `example.com`. Letters that look like others show as `xn--…`, as the browser writes them.
- **Some can't be told**: a page without an address or still loading, one with `data:` or `about:` for an address, and any address not written the way browsers write them. That is never the same as a site somebody allowed.
- **A page that is no website's**, such as a file, is called that.

A page's line says whose it is: `page "Cart" on shop.example.com`. The rest of its address isn't told to the agent, since it can hold a password.

The site is part of what a step was judged by. If a page goes to another one before the step is done, nothing is done: `The page went to another website meanwhile, so this wasn't done.` Its refs mean nothing on the new site.

## 5. Errors

These end a call before any step. The answer is one line, marked as an error.

| Words | When |
|---|---|
| `"X" isn't running; look opens it.` | `act` on an app that isn't there |
| `X is off limits to agents.` | password managers, anything with a shell in it, system settings, apps where the person approves what agents do, and apps that won't say what they are |
| `X isn't one of the apps this agent may use.` | the agent's role names its apps |
| `Agents may not use apps on this computer.` | trust is Off |
| `Another agent is using X. Try again when it is done.` | one agent at a time in an app; the next waits up to a minute |
| `Another agent is using X, and waits for the person to answer a question, which can take minutes. Try again later.` | the same, while a question is open |
| `Stopped by the person. Don't retry until they resume.` | the stop key. Checked before every action and at least every 50 ms of a wait |
| `Cancelled.` | the agent cancelled, or went away |
| `X doesn't answer.` | its window couldn't be read. An app that is slow to answer is asked again for 5 seconds, for its window and its menus. Doing something is never tried twice |

A mistake in the list itself, such as an unknown `do`, says which step and what is wrong.

## 6. Trust

| Level | |
|---|---|
| Off | no tools |
| Ask | what is known to be harmless runs; the person is asked about everything else, unless a job covers it or they said not to ask again |
| Full | nothing asks |

At every level: no off-limits apps, and no typing or pasting into password fields, by any way. That is a field the system calls one, or one whose name says so though it shows its text. Nothing is typed where it can't be told what the cursor is in: another computer's screen, a frame that can't be read. An agent gets the lower of its own level and its parent's. No answer in time is a no: a minute in thirdhand's own window, ten in a chat. The agent is told whether the person said no, didn't answer or couldn't be asked. [Questions to the person](questions.md) has the rest.

### What runs unasked at Ask

A step is judged by everything it can reach, as the app names it and not as the agent does: the control with its label, value and state; the button that Return would press; the menu item, with its whole path; the option, with the list it is from; and the words of the window around it. Two ways to the same thing get the same verdict.

It runs if all of that is known to be harmless:

- **Writing in a text field**, moving the cursor, scrolling, showing a list of options. In a spreadsheet's cell not what begins like a formula, unless it only works with what is in the sheet. A letter key where nothing is being written asks, and so do F-keys.
- **A choice that something still has to commit**: an option, a checkbox, a radio button, a number. That is a button that commits beside one that cancels, in the same dialog or an app's own window. There a button such as Apply is enough by itself; Save isn't, which may be for something else. That button is judged too, and its question shows what was chosen. Where nothing commits a choice, it counts at once, and is like a button: known, or asked. A switch outside a dialog always counts at once, and so does everything where the window says so.
- **A list that only orders or shows**: "Sort by", "Page size". An option called by a harmless name, such as Close or Plus, isn't harmless by that.
- **A row**, by a click, in a list that itself shows which one is chosen, or in a file manager. Opening one asks, unless it is a plain text file: it can ring somebody or run something.
- **A menu item** under View, Go, Window and Sort, unless its name says otherwise; Undo, whatever it takes back; and a short list of others.
- **A button or link** on a short list: Undo, Copy, Search, Settings, Back. Not if its window warns of something. What begins with a verb for looking, such as View, runs; after Show it has to be known what is shown, since others can be shown it.
- **Save**, by its button, menu or keys, where all it keeps is the open document. It asks in a page, where anything is filled in, chosen or selected beside the document, and where the window says something that isn't known to be harmless.
- **Cancel**, by what it ends. It runs under a question that asks for one risky thing, but not for one that would prevent something ("Block this payment?"), and in a dialog that is only a form. It asks where something is under way, and where it isn't known what is refused.

Whatever is unnamed, unread, mixed or unknown asks. A name that means two things in one of the languages isn't on any list. Words for risky things decide only what the question is called, and what no job and no "don't ask again" covers. So a word that thirdhand doesn't know costs a question and lets nothing through.

### What a yes is for

For one step, and for all that was judged: the control, the words of its window, the website, what is filled in, ticked, chosen and selected, also behind a dialog. It is read again just before the step, also after waiting for the front. If any of it has changed, the yes doesn't count and nothing is done. Only a clock may go on, and no further than time does, and only one that isn't part of what is asked.

The question shows sums of money first, then the step, and for a switch or checkbox which way it goes. On a website it says which, and for a frame also those around it: "Pay now" on pay.example.net, in shop.example.com. Then what its window says, what is filled in, ticked or not, chosen and selected, tabs too, the sums that stand in a list, and in a small window whatever else has a name or a text there: the recipient, the attachments, the lines of an order. In a large one it shows those with an address or a file's name and the short texts right beside the step, and of the sums the nearest. What isn't told is counted: "3 more in the window not told here: look there before you say yes". It also says if a picture that couldn't be read is beside the button. Nothing is cut out of the middle.

### What a job covers

The kinds of risk that the person read, in the apps they read. Never what is unknown or what the agent called risky. A sum of money anywhere in the question needs a job that names paying. Sign, Authorize, Grant, Approve, Call, Submit and the like are no kind of sending or publishing, so no job covers them. A step counts as soon as it was sent, whatever became of it.

### Don't ask again

The person can say it of one button, link, choice or menu item in one app. It holds for that name together with everything that is filled in, chosen and selected around it: "Add" for one guest isn't "Add" for the next. The window's title and headings belong to it too, and in a dialog or a small window all it says. On a website it holds for that site.

It can't be said of a step that is risky by name or that the agent called risky, of anything on a website that can't be told or a page that is no website's, where the window warns of something, where a longer text or a password is filled in, where the window couldn't be read whole, or where something else in it has the same name.

[How the guard was tested](guard.md) has the numbers and what it can't do.

## 7. Who is in front

thirdhand always knows which app is in front, since when, who brought it there and which app is the person's. It doesn't find out when it needs to. Each computer has one record (`FrontRecord` in the engine), kept from what the system reports. No app is ever asked, so one that hangs can neither hold things up nor be taken for the person's.

| Who brought it | When |
|---|---|
| us | we asked for this app, or for the person's to come back. With the permit that borrowed the front |
| the person | they touched the keyboard or the mouse within the second before |
| the app itself | nobody had touched anything |
| not known | it was there when we first looked, or looked again |

No system says who it was, so only the first is certain. Nothing that needs the person's leave rests on the second.

- **It says what the system said, never what we hope for.** Asking for the front to go back doesn't change the record. The system's report does.
- **An app we borrow the front for isn't the person's**, however late its report comes: up to half a second after we gave the front back, it is still our doing.
- **Asking an app to come forward can't be taken back.** One that hangs does it when it wakes, long after we gave up. That is still our doing, and it goes back at once, even if the person was typing or another app was borrowed since. This ends half a second after the app has answered anything again, or a minute after we gave up. If the person themselves goes to that app before then, it goes back once.
- **If it comes forward again later** by itself, it goes back once. If the person touched something just before, it is theirs.
- **If the person goes to another app meanwhile**, that one gets the front.
- **What isn't known counts as the person's.** After the start, sleep, a locked screen or a change of desktop, nothing is known until the system has been read afresh. Until then the front isn't borrowed, since it couldn't be given back; a step that needs it waits up to 10 seconds and then fails, saying so.

Borrowing takes 250 ms at most, of which the last 50 are kept for giving back. If the system hasn't reported within 100 ms that the front is back, it is read afresh and asked once more. As long as it hasn't reported that our app came forward, what it says is from before that, and doesn't count. If that doesn't help within another 100 ms, 400 ms after the borrowing began at the latest, the step's receipt says `The front couldn't be given back: the app may still be in front of the person's.` The log has the same for every borrowing: the permit, whose app it was, how long, and whether the front went back.

The app in front may not be the one with the keyboard: a panel can have the keys while another app is in front. The record says nothing about the keyboard, and no system reports it. So the platform asks who has the keyboard just before it sends keys. If that is another app, or the system can't say, no keys are sent.

Measured in one run on a hosted Mac (macOS 26): the report comes after 5 ms, at most 11 (39 changes). An app that hung took the front about 1.4 s after it was asked, 8 times of 8, though the call had given up after 0.3 s. The half second, the second, the minute, the 50 and the 100 ms are chosen.
