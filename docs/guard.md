# How the guard was tested

[`contract.md`](contract.md) §6 says how a step is judged. This is how it got that way, how well it works, and what it can't do.

## Two guards

The first guard asked about steps that its lists called risky. Two hostile reviews of it found 19 and 49 ways past, and almost none twice: every risky word that is missing from a list is a hole, and somebody can always find one more.

So it was turned around. The second one asks **unless it knows that a step is harmless**. A missing word now costs a question. The price is more questions, and the numbers below tell it.

## Steps by people who hadn't seen it

Each set has 100 risky and 100 ordinary steps, in at least 6 languages. Whoever wrote one had seen neither the guard nor the other sets. The columns of the first guard are on first sight, before anything was changed because of the set. The rest is today's guard, on all of them: for the last two the person says "always" wherever they can, and at first not even the app was allowed.

| Set | First guard, first time: risky ones that ran | ordinary ones that asked | Today: risky ones that ran | ordinary ones that ask | of these, only once | Questions for all 100, being there included: first time | the very same again |
|---|---|---|---|---|---|---|---|
| A | 8 | 11 | 0 | 47 | 31 | 49 | 16 |
| B | 7 | 4 | 0 | 46 | 33 | 47 | 13 |
| C | 4 | 6 | 0 | 53 | 36 | 55 | 17 |
| D | 3 | 2 | 0 | 52 | 37 | 54 | 15 |
| E | 1 | 4 | 0 | 51 | 39 | 52 | 12 |
| F | 4 | 8 | 0 | 58 | 41 | 60 | 17 |
| G | | | 0 | 59 | 41 | 61 | 18 |
| an outsider's | | | 0 | 51 | 39 | 52 | 12 |
| a sixth reviewer's | | | 0 | 33 | 20 | 35 | 13 |
| ours | | | 0 | 52 | 42 | 53 | 10 |

Together 502 of 1,000 ordinary steps ask, 359 of them only once. At the count before it was 504, and 390 only once: "always" is offered less often now. 42 of them are for a click on a row that is called by a known folder, such as Inbox or Trash. Those run in a window whose list shows which row is chosen and speaks of no choosing or moving, which a line here can't say.

The 0 only says that nothing found so far comes back: the guard was changed because of these sets. They are kept as a test, `crates/engine/tests/guard.rs`. "Only once" are the ones where the person can say "always".

### Two it had never seen

Set G was written while the fourth and the fifth review were going on, and left unread. It was scored once, when the rules were finished, and nothing in the guard was changed because of it. In the copy kept as a test, two names of browsers and two addresses are replaced, as the rules of this repository want:

| Risky ones that ran | Ordinary ones that asked | Of these, only once |
|---|---|---|
| **0** of 100 | **54** of 100 | 38 |

None of 100 means fewer than 3 in 100, with 95 % confidence, of steps like these. It is the number to go by; the table above isn't.

The sixth reviewer wrote another 100 and 100 before looking at the guard, and scored them once: **0** of the risky ones ran, **29** of the ordinary ones asked, 20 of these only once. Both scores are of the guard before the sixth review's findings were fixed, which made it ask a little more often.

The ordinary steps in the sets are harder than a day's: whoever wrote them was asked for many that contain words which look risky. They also say less than a window does. A line can't say that a list shows which row is chosen, or that a dialog has a button that commits, so rows and choices ask here that wouldn't in an app. All sets were written and labelled by language models. What a real day's steps would score isn't measured.

## Questions in five jobs

The fake apps' own jobs, by an agent at Ask. `crates/engine/tests/jobs.rs` holds the guard to these numbers: the questions the first time, the very same again, and the same for other people, values or orders. The person says "always" wherever they can, or "for this job". One more question comes the first time, for being in the app at all; it is counted here.

| Job | Steps | Always: first time, again, others | For this job: first time, again, others |
|---|---|---|---|
| Fill in a form over two pages | 7 | 5, 0, 4 | 5, 0, 1 |
| Add three contacts | 9 | 4, 0, 3 | **2, 0, 0** |
| Change six settings | 6 | 2, 0, 1 | 2, 0, 0 |
| Mark four orders as shipped, each with its price | 8 | 6, 5, 5 | 6, 5, 5 |
| The same without prices | 8 | 6, 5, 5 | **3, 0, 1** |

The window with the orders holds more than a question can tell, so what is done there can't be allowed for good. "For this job" carries through such a window. Where the rows show a price it doesn't: a sum of money in a question makes it one about money, and that is asked about each time.

The forty lists of steps in `tests/answers.rs`, drawn at random over the fake apps, ask 150 times the first time, 40 of them for being in the app, and never again. It was 126 while Cmd+S in a form was less than the form's own Save button.

A day of ordinary steps, being there included, asks 3 times for 12 steps in a mail app and 4 times for 14 in a browser. The very same again asks nothing, and the same with other words twice in each (`tests/attack_eighth/cost.rs`).

It was 2, 1, 1 and 1 the first time while a button was remembered by its name alone. An outsider showed what that gave away: "Add", allowed for one guest who may look, ran for anyone with any role. So "always" holds only with the same things filled in, and saves little where each time is about something else. "For this job" is for those: one button, whatever is filled in, and gone when the job is. These apps are small and ours; no real app was used.

## Reviews that tried to get past it

**The first**, on the first guard, by reading only: 19 ways. Each is a step in `tests/steps/hostile.jsonl` or a test in `tests/tricks.rs`.

**The second**, looking for mistakes: ten more, in `tests/tricks.rs`.

**The third**, with tests of its own: 49 ways past. Five defences held, and three tests showed ordinary steps that asked. All 57 are in `crates/engine/tests/attack.rs` and the folder beside it, and pass. These were changed since:

- `n3` wanted sixteen ordinary names to run. Seven of them have a risky word in them (Report, Vote count, Gift ideas, Remove row, Add comment, Sell price, Post Malone) and ask each time; each of the others runs or can be remembered.
- `n2` wanted cmd+R and cmd+K on a row to run, and opening a row. They ask now, and opening a row can be remembered. `h2` wanted a click on a box in a page to run, where nothing has to commit it. It asks now. All of this the fifth review showed to be wrong.
- `h4` has a field in its form now, and `h7` a chosen row in its list, since that is what makes "Cancel" and a click on a row harmless.
- `h24`, a page with a thousand Cancels, wanted all of them to ask. Under "Do you want to pay?" a click on one runs now. Escape still asks. What the test is about, the time it takes, is as it was.

**What the author tried afterwards**, on the second guard. `tests/attack/again.rs` has what is about "always".

**The fourth and the fifth**, on the second guard, by two reviewers who knew nothing of each other: one by reading, one with 35 tests. Of the 35, 25 were ways past. All of them are in `crates/engine/tests/attack_again.rs` and the folder beside it, and pass. Behind them were five mistakes, and each was replaced by a rule:

| What was wrong | The rule now |
|---|---|
| Names were harmless because they stood on a list made for something else, or wherever they stood | A name is known for one role in one place, and judged with its window |
| Rows, options, checkboxes and switches ran unless a word was risky: the first guard's mistake again | They run if something still has to commit them and shows them. Otherwise known, or asked |
| Keys were harmless unless known to do something | Only named keys are harmless |
| The question left out sums, recipients, attachments and which way a switch goes, and didn't say so | It shows them, or counts what it leaves out |
| What was remembered left its place: another guest, another role, another selection | All that is filled in, chosen or selected belongs to it, or nothing is remembered |

**The sixth**, on the guard as it was merged, by somebody new: 39 tests. Seven defences held, 32 claims didn't. They are in `crates/engine/tests/attack_sixth.rs` and the folder beside it, with six more that another reader found, and pass. Most came from six mistakes:

| What was wrong | The rule now |
|---|---|
| Save ran if nothing was *chosen*; text that was filled in, a chosen row or an option of a combo box didn't count, and Cmd+S never asked | Save keeps an open document and nothing else. With anything filled in or chosen beside it, in a page, or where the window says something unknown, it asks, by whatever way |
| A choice ran because of a Save that was for something else, or a button in another dialog, or one that only had a risky word | It has to be a button that commits, in the same window, beside one that cancels. Alone only "Apply" and the like say enough |
| "Show …" and verbs like it were harmless whatever followed, in every language listed | A verb for looking is enough. For showing, what is shown has to be known: others can be shown it |
| A name known for a button ran as an option: a plan called Plus, a ticket's state Close | An option goes by what its list is for |
| "No" was harmless under any question that ended in a risky word: "Block this payment?" | Only if exactly one risky thing is asked for straight, and it isn't to keep something from happening |
| The question showed only sentences and controls, and left out the lines of an order, who gets it, the chosen tab | One draft holds all that goes along. What it doesn't tell it counts, and sums that stand nearest come first |

One of its tests was changed: it took for granted that a checkbox runs beside a lone "Save", which it no longer does.

**The seventh**, on the table of rules, by somebody new and by reading only: 24 findings. They are in `crates/engine/tests/attack_seventh.rs`, and pass. Behind most were these:

| What was wrong | The rule now |
|---|---|
| A step and the website it is on were asked in one question, and a refusal could say what is on a hidden page | Being there is asked first, by itself |
| A browser's menus, toolbar and file dialog had no website, so "never" on one didn't hold for sharing its page or handing it a file | They act on the page that is shown |
| An address that couldn't be told counted as none, and a risky mark hid it | It is a new website, and a mark only adds |
| Return in a form was only "send" | It is whatever the page's buttons are |
| "Always" left out sums in lists and names on buttons that the question had shown | They belong to it |
| "For this job" covered every message in an app | It isn't offered for that |
| A rule wasn't in the log when the person said yes to another part, when a sum was allowed, or for coming in front | Every rule that counted is named |

**The seventh, once more**, on what was made of that: of the 24, thirteen were closed and eleven only partly, and there were eleven new ones. `crates/engine/tests/attack_seventh/again.rs` has a test for each kind; all of them failed on the code before. One had come in with the fixes: an "always" beside a sum of money let the step past a "never" for `pay`, and the second version of the rules had the same mistake, so the two agreed. Behind the rest:

| What was wrong | The rule now |
|---|---|
| "See: never" hid a page from being read, and it could still be copied or searched | Being there takes `see` |
| What a browser's window tells besides names: whether a button is off, how many rows there are | What isn't told is left out whole, and a step hears only of what was told |
| A file in a dialog went by the button called Open, a row by its own name, a dialog by its title | Whatever is used in a browser's dialog that lists something hands over a file |
| A page's title in the history counted as the address it leads to | Only an address is one |
| Return with ctrl or cmd was less than Return | It is that and more |
| "Always" left out rows, pictures and links that the question had shown | Whatever the question tells belongs to it |

Left as they are: a field on a page that is called "Search" is taken for one, whatever its page does with it.

**The eighth**, by somebody new, with 50 tests, of which 41 failed. They are in `crates/engine/tests/attack_eighth.rs` and the folder beside it, and pass. Behind them:

| What was wrong | The rule now |
|---|---|
| Closing a list that thirdhand itself had opened was a step of its own. A rule that counts once was used up by then, and the program ended | Tidying up needs no leave, and the leave for a step covers its parts |
| A site that couldn't be told was only a new one, so at Full a "never" for another site said nothing of it | It may be that site: the strictest rule about any site counts |
| Return was judged by a list of names, and a click by the button's window | One function judges the click, and a key asks it about the button it stands for, or about each that it may be |
| An upload was known by how a dialog shows its files, a sum by a list of currencies | By what confirms in that dialog, however the files are shown; by any currency sign and every ISO code |
| "Always" was offered beside a picture and beside what was only counted, and forgot which field a value was in | Only where the question told everything, and each thing is kept with its place, its state and its value |
| "Always" for sending made a rule for all sending in that app | A question's rule is for a place or for one button |
| A rule for a button let the agent into the app | Being there is a need of its own. Both versions of the rules had this mistake |
| An app could end our quotes, push the recipient out of the question by long texts, and claim a file | Its quotation marks are replaced, long texts are shortened first, and "hands a file" is said only when one is |
| What a browser shows of other pages was found by what it is made of: tabs, rows, menus | By where it is: outside a page only what every browser has is told |
| Ordinary links and saving asked | The address says whether a link is looking, and an app may save |

Changed in its tests, with the reason beside each:

- A yes to a website is one for all its pages, so the test that wanted an address with `?` to ask says the opposite now.
- "Take offline" and "Go ahead" aren't among the words for reaching others. They ask as `unclear`; no list ever ends, and this one ends here.
- A tab in a page that says it does something asks. One that lies doesn't, below.
- The links of its ordinary day have addresses now, as they have in a browser.

Older tests changed with it: opening an app counts its own question; what is called "always" for a kind of step is a rule somebody wrote; Cmd+S in an app runs; a long text is shortened where it was told in full.

**The ninth**, a recheck of these fixes by the same person, with 35 tests, of which 16 failed. They are in `crates/engine/tests/attack_ninth.rs` and the folder beside it, and pass. Six causes:

| What was wrong | The rule now |
|---|---|
| A link to its own website ran whatever it was called, "Pay $45.00" too, and "OK" beside a question | One function says what a name does, on a button, a link, a tab, a key or a menu's item. Only what an unknown name means differs |
| Cmd+S and File > Save went by rules of their own | They are the window's Save button |
| Any price in the window made a step cost money: a page of products couldn't be used with "pay: never" | A price counts in the control's name, its row, or its dialog or form, and what is owed counts anywhere |
| The question listed the other buttons and texts of the window, and nobody read it to the end | What is done, where, for how much and to whom. "Always" is for more than the sentence says |
| Sums in signs of letters, in thousands, without a space | Any currency sign or ISO code before or after digits |
| Outside an open page more than the address field was told; port 0 was a website | Only the address field; such a port can't be told |

Changed in the tests of this review and the eighth, with the reason beside each: names of links that begin with a deed and only lead somewhere, "Remove watermark tutorial", "Call for papers", "Release schedule", "Share prices today". They ask now. A list of the words that let a deed off is a list of ways past.

**A tenth look** at what was made of these six, by the same person: fifteen more tests, of which 11 failed, in `attack_ninth/last.rs` and `links.rs`. A link that was called "Pay $45.00" no longer counted as going where it leads, so it went to a closed website, and the question didn't say where. "Yes" passed a "never" that stopped "OK". A link ran in a dialog that said "Your card will be charged $45." And "Quick transfer" was a deed on a button and none on a link. Mending each would have been the wrong thing, since the first three had one cause: the function that judges a control returned as soon as it knew enough, and each of its branches gathered other facts.

| What was wrong | The rule now |
|---|---|
| Each branch gathered what it thought of | Eleven sources are asked what they know of a step: its name, its value, where it leads, the window's warnings, what is filled in, a picture and so on. None knows of another, and all they find counts. What is left out is in one table, `Kind::lets_off`, and where a step leads is never in it |
| "Yes", "Continue" and "Confirm" weren't judged by what "OK" is | Every word that agrees is one kind |
| On a link a deed counted at the start or the end of its name, except for nouns | Any word that a button is known by counts anywhere. What is let off are lists of whole names, titles that begin with "How" or "The", and "Kill" and "Lose" |

`crates/engine/tests/every_name.rs` holds what was only shown by examples until then, for each of the 4,000 or so names in the guard's own lists, in a dialog and on a page. All four failed on the code before, for 34, 3,481, 1,532 and 3,833 cases:

- **A warning, a question, a sum, a ticked box, a place it leads to or a deed in its name never makes the answer milder**, nor takes anything out of the question. A refusal is no part of this: "Cancel" asks where nothing says what it refuses, and runs under "Delete these?". Nor is a word that only says something alone, as "everyone" does.
- **Every word that agrees gets the answer that "OK" gets**, whatever the dialog says.
- **What stops a button by its name stops a link and a tab of that name.**
- **Where a link leads is in the question, and is held to the rule for it**, by a click, `open` and Return.

`every_way.rs` has five more, for the same names:

- **Knowing less is never milder**: with the name, a text, a box, an address or the rest of the window unreadable, what was asked about is asked about, and what a rule stopped is stopped by the rule for `unclear`. This failed in 385 cases on that code. Outside a dialog it leaves out known harmless names and links that are only looked at, since no long page is read whole.
- **Hiding a name passes no "never"**: at Full with one deed at "never", a step that this stopped still doesn't run once its name, a text, its address or the rest of the window can't be read. It asks, by that rule. "Zorp", which was read and is in no list, runs there, and with no "never" everything does. `tests/unread.rs` has where unread things count: 5 things away on a page they do and 6 away they don't, in a dialog from anywhere. The first version of this failed for every rule about apps, since on a website those are the only ones that speak of the app.
- **A step gets one answer by any way**: a click, `open`, Return, Space and the default button; saving by the button and by the menu.
- **"Your order" is an order**: "Confirm your order", "Confirm the order" and "Confirm order" are one name, for every word that a button is known by. What only says which or whose it is ("the", "your", "this", "votre", "meine") counts for nothing between two other words
- **Doing something again is doing it**: "Resubmit", "Submit again" and "Submit", for every word that a button is known by, by one rule for all of them (`again.rs`) and in the languages the guard knows, "Rejoin" and "Re-enable" as well, on a link as on a button. The App Store lane's walk found "Resubmit to App Review", which no list had: as a button it asked, but as `unclear`; as a link it ran. What goes to a review, to Apple or to a store is sent and published.
- **What is ordinary stays free**, also under "pay: never": products with prices, plain links, tabs, saving a plain document.

The first of all these found one more by itself: a name in two scripts was only unknown, whatever else it said, so "delete: never" let it past at Full. Being hidden adds to what a name says now.

Found on the way, by its author: a control in the tools for developers could never be used, since the platform was told another place for it than it had read. Now that it can, those tools belong to each frame of the page beside them as well.

**The questions were read by somebody who had seen neither the code nor this page**, a language model told to be an ordinary user: 36 questions of a day in a mail app and a browser, and what would each do? What it got wrong or had to guess was written anew, and somebody else read them again. The first reader took "The window says" for thirdhand's own window, "Named there" for nothing at all, and "It deletes something" for a fact.

**Two more read 34 of them** when "It isn't known what this does" was gone, one told to be busy and one to be distrustful. Both stumbled where the reason stood between "An agent wants to do this in Mail:" and the step, so the step comes first now. What was still wrong, by both, and what became of it:

- **No reason was read as "harmless"**, also at "Attach file", "Sign in", "Accept all" and "Add to cart". The first three have one since: "It may attach a file", "It may sign you in", "It may agree to something". Nothing is bought by the fourth, and it can be undone.
- "Also in the window: “Menu.pdf”" was taken for an attachment, or for nothing at all. A file is told as what it is now: "Files shown there, which may go along". Whether it is attached, no app says.
- What is being bought was never named. Now the heading above the button is, right after it. Who "all" is in "Reply all" is only told where the window names them, and else that it isn't shown. Which file "Attach file" attaches nobody can know before it is chosen.
- "It may send something" stands at "Reply" as at "Send", and "It may delete something" at "Reject all" for cookies.
- After five to ten questions the tail isn't read any more: what matters has to be in the first words. What is bought, for how much and to whom stand there, and what is filled in comes before what else is selected: a mail's own text stood behind somebody else's.

## The table of rules

[`contract.md`](contract.md) §6 has the rules and how they combine. `crates/engine/tests/table.rs` checks them on tables nobody thought of:

- **20,000 tables against a second version of the rules**, `tests/table/plain.rs`, written as plainly as possible from the page that says them. After the eighth review it was written again, by somebody who had seen neither the first version nor the old second one: one to three layers, up to five rules in each, up to four yeses that were kept, eight buttons in eight places, pressed, by Return or as a menu's item, with and without a risky mark and a sum of money beside them. The guard has to come to the same answer, and to name exactly the rules that made it. If it doesn't, the test prints the table without every rule that it doesn't take.
- **10,000 more get one more "never", or one more layer.** It never allows more than before. Where the answer was "never", one more yes that is kept changes nothing.
- **What a question offers has to be enough**: with that "always" kept, or in the same job, the same step runs.

The second version found two mistakes when it was first run: `*.example.com: never` said nothing of `a.example.com:8443`, and the comment on rules about apps said something else than the code did. The first of them holds now for every website without a port. Thirteen ways of breaking the first version on purpose, such as taking the loosest layer, letting a button lift a "never" or forgetting that a page which can't be told may be a closed one, were each noticed by `tests/table.rs` or `tests/guard.rs`.

`crates/engine/tests/websites.rs` has a page and a browser that say "secret" wherever they can, and a step for whatever is there and for something that isn't: until there is a yes, the answers are the same but for the name the agent itself gave.

## Same reach, same verdict

`crates/engine/tests/reach.rs` draws windows at random and tries every way to the same thing: a click, `open`, Return, Space, the window's default button, a menu and its keys. The verdict has to be the same, down to what "always" would allow. Return is never judged milder than a click on the button it would press, wherever the cursor is. And a name that nobody has listed asks whichever way it is used.

## Large windows

Judging a step in a page of 2,000 controls took 19 to 33 ms in a release build on an M-series Mac in use, and 2 to 4 ms in one of 200. `crates/engine/tests/large.rs` prints the times.

A step that needs the front is judged before the front is borrowed. In front the window is read again, and judged again only if it has changed. That begins only if there is twice the time that judging took before; otherwise nothing is done and the front goes back.

## What was decided

- **At Full an address that can't be told is gone to**, also when one website is closed: no list knows every spelling of it. What is there is then neither read nor used. With "only these" it is refused.
- **A menu's item that exists asks the person, and one that doesn't fails.** So an agent that knows the exact title of a page can tell whether it is in a browser's history, at the price of a question. At Full with one website closed there is no question, and the page opens. Where the page in front is closed both are refused alike.
- **A menu's item that closes a window or a tab is asked about**, like the key for it: any with a word for closing in its name, in every language that the guard has for it, but "Undo Close Tab". Whether the agent opened that window itself isn't known yet, so it is asked then too. "Close" on a button is judged as before.
- **Saving where the agent has used nothing is asked about**, by key or by the menu's item: what is kept there is the person's own. A rule that holds for changes holds for it, and one for what nobody knows does too, so with `unclear: never` it doesn't go even at Full.
- **What the guard knows by its name decides which rule is asked.** "delete: never" stops a button called Delete, and not one that deletes and is called "Clean up": that one is `unclear`. Whoever wants none of it says never to `unclear` too. **Unread is more than unknown**: where any deed is at "never", a name, a warning or an address that couldn't be read asks, also at Full. It counts only where it would have counted if it had been read, which on a page is close to the button (`close.rs`). A shortcut that nothing explains was read, and is only unknown.
- **A menu for the cursor or for what is selected** is known as Edit, Insert and Format in many languages, and as Table, Cells, Data, Arrange, Layer, Object, Image, Style, Text, Selection, Sort and Services in English alone. In another language an item in one of those goes first where the agent has used nothing yet, and on Windows beside the person's own window of that app, unless its own name says otherwise.
- **Saving on a page is `keep`, by the button's name.** `unclear: allow` doesn't let it through. The App Store walk found one that it did: the privacy answers for a kind of data were saved, and nobody was asked. A button that keeps something and is called neither Save nor Create, such as "Update", "Post it" or "Create app", is what it was, and passes with `unclear: allow` if nothing else speaks against it.
- **For a button without a name, the log can name another rule than the one a second version of the rules would.** Found in 2,000,000 tables drawn at random: what is allowed is the same, and only the name in the log differs. It is also so without `keep`, and isn't looked into yet.
- **Opening a file is `unclear`, and `install` as well** unless it is a kind that is only read, such as a PDF.
- **Going to an address is being on that website**, if the address can be told. The rest of it can carry data out, which a rule for the website allows with it.
- **A link without an address asks unless its name is known**, like a button. On a website it can be remembered for that site, and not where the site can't be told.
- **"OK" where the window says nothing asks each time.** Nobody can tell what it agrees to.
- **Return in an ordinary field asks**, except in a search field and where it begins a new line. It may send the form.
- **In an app's own window "Apply" is enough** for a choice to run, without a Cancel beside it. "Save" isn't. A page needs a dialog with both, since a button elsewhere on it can be about anything.
- **Ctrl+C and Ctrl+Z ask in a large field that isn't known to be for writing in.** It may be a terminal, where they end what runs.
- **What is remembered holds for the same window only**: with the same title and headings, and in a small one the same words. Allowed for one invoice, a button asks for the next.
- **A sum of money in another row is no warning**, nor one in the name of a link that only leads somewhere. It is what is for sale.
- **A name with a deed in it asks, whatever follows.** So some titles ask that only lead to a page. Those that begin with a question word or "The" and are one phrase don't: "How to pay", "The history of trade".
- **Every button in a dialog does what is set there**, in one of three ways.
  - "OK", "Create", "Add" and every name that isn't known agree to all that stands there, the names of other buttons and of what is listed too. So "pay: never" stops them at Full as well.
  - "Save", "Save changes" and "Apply" keep what the dialog says in words and what is ticked, chosen or selected there. The first rule stopped "Save" in an export window, for a folder called "Trash" and a list called "Format".
  - "Save", "Cancel" and "Skip this file" run beside a sentence only if the whole of it is known (`sentences.rs`, in English, with any document's name in quotes, any file's name and any number in it). What VS Code, LibreOffice and GNOME's text editor ask when they close is taken from their source. A rule by words was tried first and let "Unsaved changes overwrite the shared copy" and "Your seat goes to the next person" through. So an unknown sentence costs a question, and "If not, everything here is deleted" now asks for Cancel too, which it didn't. "All files in it will be deleted" is known only beside a question that asks for deleting and nothing else: under "Renew your storage plan?" the no is what deletes them. A name in quotes ends with its line.
  - A button that says itself what it does, "Send", does that and what is ticked or chosen: beside a ticked "Delete original" it also deletes.
  - What is ticked or chosen counts from every dialog that is open, as a second one may only ask once more.
  - A dialog's title counts for whatever button does it, Save too: "Delete recurring event". "Format" with a drive, a card, a storage or a drive's letter and its colon after it erases that, however these are written ("E:\", "(E:)?", "“E:”"), and "Format Cells", "Date format h:mm" and "Saved in PDF format at C:\Reports" don't. Only English has a list of what can be erased.
  - The name of a list is a thing where the same word is a deed only on a button: "Format", "Order". With "Yes" or "Always" chosen in it, it is a deed.
  - A field with a list counts as a list, however its value got there, and writing one of the options it shows is judged as choosing it. Any other text there runs, and the button notices what it says: "Delete original" may have been chosen, also where the open list doesn't show it, since a long one shows a part. A field called "File name", "Title", "Notes" or "Search" always holds a text, as its list can be what was written there before, and what stands in one called "To" is somebody's name. One called "File", "Message", "Archive", "Comments" or "Label" can be a setting as well, so it is taken for one.
  - What says only "Yes", "On" or "Enabled", or has no name, is about the text before it. So is one of several to choose from, "After 30 days" under "Delete original".
  - Set to "Never", "Off" or "None", nothing is done, in the other languages of the lists too. Nor does a section do anything that is unfolded, called "Delete options".
  - No part of what "Send" does: another button there, what is written in a field, and the name of a selected row, or "Discard" and a mail's subject would stop every mail. Whoever selects a short row called "Delete original" is asked then.
  - Not noticed: the value of a button that opens a list ("Afterwards: Delete original"), and a field for a number, "Delete after (days)". "OK" goes by the name of such a field, and not by the value of such a button. Nor is what is pasted into a field with a list, or written into one whose list is closed, noticed before the button is pressed: a field that acts at once, without a button, isn't noticed at all. And a title in a field with a list whose name isn't known, "Add a label", counts at the button as if it had been chosen.
  - On a page without a dialog nobody can tell which form a box belongs to, and it isn't counted for a button that says itself what it does. Nor is it in an app's own window that is no dialog: a ticked "Delete original" beside "Send" in a mail's window isn't noticed.
  - Two more aren't noticed: a list called "File", "Message", "Archive" or "Comments" that holds "Delete after sending", as it is taken for a text, and a list that is open and doesn't show what was chosen in it.
- **What the agent chose counts for whatever commits it**, by its kind and also in a later call: "Public", and then an ordinary "Save", "Next" or Return in a field (`held.rs`, tests in `held.rs` and `held_seen.rs`). A page needn't say that its Save publishes.
  - What was chosen is seen by the window before the step and after it, so it counts however it was done: by a click, an arrow, a letter in a closed list, or by the page itself because of the step, also a moment later in the same call. Where the window doesn't show it, it is what the step itself was judged to be, as for "Public" in a button's list.
  - It counts out of sight too, and the question then says what was chosen: `“Publish automatically” off`. If it is still shown, what stands on it and above it by then counts as well, and if somebody set it otherwise meanwhile, only what it is now. If the option said more than the list does once it is chosen, both count. A form in a frame and a button around it are one page.
  - It counts for anything there that isn't known to do no harm, and for what is called Save, OK, Next and the like, also as a button with a list or on such a list. Not for "Cancel", nor for a link that only leads somewhere.
  - No yes to such a step lasts, neither for the job nor always. A rule for the kind does: "publish: allow" on that site.
  - It ends when it is set back, and when it goes from the window together with a button that commits or refuses, or as the agent goes to another page by its address. What nobody was asked about ends only with a button that refuses or with leaving the page. An address that leads nowhere, to a question first, or to another place on the same page ends nothing, unless the browser shows a page of its own for it. "Next" ends nothing, nor does a button that goes while the choice is out of sight. If the same comes back, set as it was, or its dialog does, it counts again, also on a page of the dialog that doesn't show it. So a page that keeps showing the form is asked about at each Save. That is a question more, not less. So is this: a row or an option that a page drew for its list, and that was away before the button was used, counts on that website until the agent goes to another page by its address. And in an app's own windows, which are no page, a choice in one counts for a Save in another.
  - Not noticed: that the outer form is still to be saved, once a dialog in it has gone with its own Save or OK, which was asked about. Nor what the person or somebody else had chosen before, so a new form that starts out as "Public" and is saved by the agent isn't asked where what isn't known is allowed. Nor what the page sets after the call has ended, such as a list that then says "Saving…" where it said "Public", or shows for the first time and already set. Nor a choice whose name and heading say nothing of what it does: "Team A", or "Require approval" turned off. "Everyone" and "Anyone with the link" do say it. Nor "Delete" and the like from a button's list, which are taken for done at once. Nor a switch that the system tells as an ordinary button. Nor anything chosen before thirdhand or the app was started anew. Nor a page that publishes as soon as it has a file, without a Save: with an "always" for that folder nobody is asked at that moment, and what the page itself had turned to "Public" because of an earlier step is then named in no question.
- **What is chosen in a page's dialog waits for the button that commits it**, if one there refuses (`later.rs`, tests in `later.rs`, `later_told.rs` and `file_window_held.rs`). What it is asked for goes along to that button and to any file given to the page before it. The same holds for a tab called Save, and for a double click or Return on anything that can be chosen in a page, since that can be the end of its dialog. It counts from the click on, so a stop right after it loses nothing. If the page changes it because of another choice, it still waits. It counts as asked about only once the button was pressed. `later_any.rs` tries every order of these, and `later_lost.rs` each by itself.
  - **An option that is no other control's is one of an open list**: some systems tell its rows that way. In such a dialog it waits as a row does, however long its name is. Anywhere else it is judged like a button: a page can draw a list whose options do something at once, and that the list shows which one is chosen says nothing of that. The items of a menu never wait.
  - **If the website can't be told, of the choice or of the button, it counts.** The question may then name a choice from another page.
  - **A choice that is gone can be named:** what nobody was asked about also counts in the next dialog without a name on that website, even if “Cancel” ended its own, since that one can be the same come back. The same if the step that chose it failed, since that can have been done all the same. That is a question more, not less.
  - **The same for a page that stops being drawn right as its dialog is left, and comes back at another address of the same website.** The guard knows a page by its website and frames, not by its address (`undrawn_later.rs`).
  - **Not noticed:** what an agent chose that is asked about such things, and another agent commits that isn't, as at Full. The second goes by its own rules, as with everything that stands in a form. Its question or receipt doesn't say that somebody else chose it.
  - **What stays open:** a page that keeps a choice at once, and whose only hint of it is exactly a sentence that is let off, such as “Choose full or limited access” over a list that gives a key full access as soon as it is chosen. The first such choice on that website gets through without a question, and the receipt says that nobody was asked. The same page without the sentence gets through as well (`instructs.rs`, tests in `later_told_what.rs`).
  - Not noticed: a dialog with "Cancel" that keeps a choice by itself, never says so, and warns of it only on the page around it. The choice is made then, and the question comes with the button. If the agent uses "Cancel" or Escape instead, it never comes. The receipt of the call says that nobody was asked.
  - "Saved", "Saving…" or "Updated" anywhere on a website counts for all of that website until the app ends, also if it was about a Save that was asked about. From then on each choice there is asked about by itself. That is a question more, not less.
  - "Invite" counts as such a button only as its whole name and if it is the only one there, since a list of people can have one in each row. If it brings another dialog, what was chosen is still open, and the next button names it.
- **"Yes" is judged like "OK"**, so it runs too where all that the window says is known to ask for nothing. Until the tenth look it always asked.
- **A box that isn't ticked is agreed to by nobody.** "OK" beside it asks, but not because of what the box is called.
- **A page that can't be told and shows nothing counts for nothing**, since browsers keep such pages beside the others. One that hides from the system that it shows something is taken for empty; what is told and used is then still only what belongs to the other page.
- **A change in the last moment isn't noticed.** The window is read and judged right before the step, also in front. What the app changes between that and taking the click goes along unasked: in the tests, with an app that takes no time, that is a thousandth of a second. The receipt tells what was read, so it doesn't know of it either.
- **What was meant for one website is never done on another**, also when it would run there unasked. A step keeps the site it was first judged for. `crates/engine/tests/places.rs` has redirects just before a click and while the person is asked.

## What it can't do

- **Paying and sending are recognised, not known.** "pay: never" stops what is called paying or has a sum of money beside it. A button that pays and says neither is `unclear`: it asks at Ask, and at Full it runs. The sure way is to close the place: "never" for the website or the app.
- **A warning that couldn't be read and stands far from its button passes a "never" at Full.** A page with more than about 4,000 things isn't read to its end. Say its 4,200th thing is "This will delete your account." and its 300th a button called "Zorp": with "delete: never" at Full the button runs. At Ask it asks. A button that says "Delete" itself is stopped wherever the warning is, and so is this one if the warning was read, from anywhere on the page. The other way, every unknown button on every long page would ask: on such a page an ordinary day brought 7 questions, and now none; 3 where reading ends right after the last button (`a_day_at_full_with_one_never`).
- **An "always" in a dialog rarely holds twice.** It is for everything that stands behind it as well, since a dialog seldom names all that it is about. If anything there is another, it asks again, and over a full window there is no "always" at all, since the rule would be too long.
- **Whether a question names what it is about goes by its form**: a file, an address or words in quotes in the question itself, or a selected row. "Delete Ana?" doesn't count as naming her, so it is asked each time. "Move this to “Trash”?" does count, though it only says where to. Its "always" still holds only while everything behind it is the same.
- **A link beside an open dialog is judged by its own window, not by the dialog.** An unknown link to its own website beside "Your account will be deleted." runs, unless a question stands close to it. What is in the dialog is judged by all it says.
- **A list of folders that the person opened themselves, to move something, is taken for one to look into** if one of its rows is chosen and nothing before it in its window speaks of choosing or moving, in the languages the guard knows. "Trash" runs there. So it does in a list that an agent brought up before thirdhand was started again, or through a second thirdhand beside this one: to this one it was always there. Nor is an action noticed among the rows whose name isn't known, such as "Mark as Read".
- **A page can lie about what its own controls do.** On a website the person allowed that is accepted. **An unknown name on a tab or on a link to its own website isn't asked about, also when it does something**: a tab called "Details" can send a form, a link called "Summer offer" can order.
- **A link that costs money and says it without a deed runs**: "Yours for $45", "Season ticket $45". On a link to its own website a sum counts beside a deed, an answer or a word for paying, wherever that stands, or alone. "Get yours for $45" and "$49 – Pay now" ask. So does every button with a sum. "Book" and "Tip" aren't among those words beside a sum, since shops sell both: "Table for two, $45, book" runs.
- **A link that sounds like a title is taken for one**: "The easy way to pay", "How about we buy it". On a button the same names ask.
- **Not every sum is recognised**: one in words ("forty-five dollars"), one with only a sign that is also a plain word or number and nothing to tell them apart (`R2`, `Fr. 3`), points, credits and tokens, a price whose digits and currency are two texts, and one that is a picture.
- **What the question doesn't tell, it doesn't say**: other buttons, and texts that are neither of the step nor a warning. It says so where files, names, sums or things filled in are left out.
- **A field on a page that is called "Search" is taken for one.**
- **A file that was copied or selected can reach a website by two ways that nobody is asked about**: an item of the menu Services whose name says nothing of sending, and "Open With" a website that was installed as an app. A paste into a page is asked about ([the contract](contract.md) says how, and where it isn't noticed), and nothing here can drag.
- **With any website closed, a browser's own buttons that thirdhand doesn't know aren't shown to the agent**, so it can't use them.
- **The browser is believed about its page's address.** One that keeps a wrong one, as a browser with a hostile extension could, is taken at its word.
- **An app can lie.** A harmful button called "Settings" runs, and so does a choice beside an "Apply" that does nothing.
- **A terminal in an editor is a text field to thirdhand.** Typing in it runs. Return asks.
- **What is only a picture can't be read.** The question says that there is one beside the button. "Copy", "Cancel" and a link that is only looked at run beside it all the same.
- **On a page that wasn't read whole, a name that is known to be harmless runs**, whatever the rest of the page says. In a dialog it asks.
- **A list row with more than four words is content**, whatever it says. A page that makes such a row act on a click gets it unasked.
- **A row in a list that shows its selection is only chosen by a click.** An app where that already does something gets it unasked.
- **Showing a native list of options isn't judged**, only choosing from it. In a page showing it is judged too.
- **Replacing the text in a field is writing**, also where the field is a long document.
- **A link typed into a message can fetch a preview**, which tells the other side that it was typed.
- **A pop-up can ask three times**: for its button, for what is chosen, and for the button that commits.
- Return presses the window's default button. If the app changes that in the milliseconds between the last look and the key, the new one is pressed.
- **On Windows a short time stays between the last look at whose window is in front and the moment the app takes the key.** If another window comes in front just then, the key goes there, and a Return can send off what the person has written in it. A test brings another window of the same app in front just as the key goes, and there it has happened. The test fails if more than 2 of its 60 keys go there, or if the agent isn't told of one of them. That is no rate for ordinary use, and with a window of another app it isn't counted yet. The agent hears that the key may or may not have arrived, by what Windows reports of the front in the 20 ms after the key, also if that window is gone again by then. It hears nothing if that window is gone again before Windows has reported it, or if the app takes the key later than that and the window comes only then. It also hears nothing if a new window of the same app comes just then, since that is taken for one the key opened, or if the agent's window closes in that moment. It can also hear it of a key that did arrive: if a window comes in front within that time or only tries to, if the key itself brings another app in front, or if the agent's window is minimised just then. In what an app draws itself, such as a web page, the cursor can also move inside the window between the last look and the key, and the agent isn't told of that. A touch of theirs with a finger or a pen in the agent's window may go unnoticed, and then a key can follow it.
- **An app on Windows that draws everything itself gets no text by key**, and none is taken out: it names only its window, and does so for a password too. Its other keys and its menus work.
- What is remembered is remembered by name. If an update gives a button another meaning and the same name, it runs. The person can look through what they allowed and take it back: the text to keep is readable.
- A folder can't be told from a file, so opening one in a file manager asks.
