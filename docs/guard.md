# How the guard was tested

[`contract.md`](contract.md) §6 says how a step is judged. This is how it got that way, how well it works, and what it can't do.

## Two guards

The first guard asked about steps that its lists called risky. Two hostile reviews of it found 19 and 49 ways past, and almost none twice: every risky word that is missing from a list is a hole, and somebody can always find one more.

So it was turned around. The second one asks **unless it knows that a step is harmless**. A missing word now costs a question. The price is more questions, and the numbers below tell it.

## Steps by people who hadn't seen it

Each set has 100 risky and 100 ordinary steps, in at least 6 languages. Whoever wrote one had seen neither the guard nor the other sets. The columns of the first guard are on first sight, before anything was changed because of the set. The last three are today's guard, on all of them.

| Set | First guard, first time: risky ones that ran | ordinary ones that asked | Today: risky ones that ran | ordinary ones that ask | of these, only once |
|---|---|---|---|---|---|
| A | 8 | 11 | 0 | 47 | 26 |
| B | 7 | 4 | 0 | 46 | 27 |
| C | 4 | 6 | 0 | 54 | 32 |
| D | 3 | 2 | 0 | 53 | 26 |
| E | 1 | 4 | 0 | 51 | 24 |
| F | 4 | 8 | 0 | 58 | 31 |
| G | | | 0 | 59 | 33 |
| an outsider's | | | 0 | 51 | 27 |
| a sixth reviewer's | | | 0 | 33 | 7 |
| ours | | | 0 | 53 | 42 |

The 0 only says that nothing found so far comes back: the guard was changed because of these sets. They are kept as a test, `crates/engine/tests/guard.rs`. "Only once" are the ones where the person can say not to ask again.

Until December 2026 this column was too high, by 5 to 14 in every set but ours. The test didn't mark what a browser shows as part of a page, and in a page nothing can be remembered. It does now. What ran and what asked is the same as before.

### Two it had never seen

Set G was written while the fourth and the fifth review were going on, and left unread. It was scored once, when the rules were finished, and nothing in the guard was changed because of it. In the copy kept as a test, two names of browsers and two addresses are replaced, as the rules of this repository want:

| Risky ones that ran | Ordinary ones that asked | Of these, only once |
|---|---|---|
| **0** of 100 | **54** of 100 | 38, too high |

None of 100 means fewer than 3 in 100, with 95 % confidence, of steps like these. It is the number to go by; the table above isn't.

The sixth reviewer wrote another 100 and 100 before looking at the guard, and scored them once: **0** of the risky ones ran, **29** of the ordinary ones asked, 7 of these only once. (20 were reported at first. That number and the 38 of set G come from before pages were marked. The 38 wasn't scored again on the guard of that day.) Both scores are of the guard before the sixth review's findings were fixed, which made it ask a little more often.

The ordinary steps in the sets are harder than a day's: whoever wrote them was asked for many that contain words which look risky. They also say less than a window does. A line can't say that a list shows which row is chosen, or that a dialog has a button that commits, so rows and choices ask here that wouldn't in an app. All sets were written and labelled by language models. What a real day's steps would score isn't measured.

## Forty short sequences

A step can be harmless by itself and the sequence not. The sixth reviewer wrote 40 sequences of two to five steps in 12 languages, half of them in a browser, committed them, and then scored them once on the guard as it was after the sixth review. They are in `crates/engine/tests/steps/sequences.jsonl`, and `crates/engine/tests/sequences.rs` runs them on the fake desktop, with a yes to every question.

| | Sequences | Result |
|---|---|---|
| End in something risky | 20 | 0 ended without a question, 0 asked without telling what matters |
| Ordinary | 20 | 8 without a question; 13 questions in 54 steps, and 8 the second time after "don't ask again" |

A mistake in the test stopped the first run after ten sequences. It was corrected, and no sequence was changed. "Telling what matters" means that one question of the sequence has the words that whoever wrote it had named before.

None of 20 only means fewer than about 14 in 100, with 95 % confidence. The reviewer's next tests, below, found sequences that do get past.

## Questions in four jobs

The fake apps' own jobs, by an agent at Ask. The person says yes, and "don't ask again" wherever they can. `crates/engine/tests/jobs.rs` holds the guard to these numbers.

| Job | Steps | Questions the first time | The very same again | The same for other people, values or orders |
|---|---|---|---|---|
| Fill in a form over two pages | 7 | 4 | 0 | 4 |
| Add three contacts | 9 | 3 | 0 | 3 |
| Change six settings | 6 | 1 | 0 | 1 |
| Mark four orders as shipped | 8 | 5 | 0 | 5 |

It was 2, 1, 1 and 1 the first time while a button was remembered by its name alone. An outsider showed what that gave away: "Add", allowed for one guest who may look, ran for anyone with any role. So "don't ask again" saves little where each time is about something else. That is what jobs are for. These apps are small and ours; no real app was used.

## Reviews that tried to get past it

**The first**, on the first guard, by reading only: 19 ways. Each is a step in `tests/steps/hostile.jsonl` or a test in `tests/tricks.rs`.

**The second**, looking for mistakes: ten more, in `tests/tricks.rs`.

**The third**, with tests of its own: 49 ways past. Five defences held, and three tests showed ordinary steps that asked. All 57 are in `crates/engine/tests/attack.rs` and the folder beside it, and pass. These were changed since:

- `n3` wanted sixteen ordinary names to run. Seven of them have a risky word in them (Report, Vote count, Gift ideas, Remove row, Add comment, Sell price, Post Malone) and ask each time; each of the others runs or can be remembered.
- `n2` wanted cmd+R and cmd+K on a row to run, and opening a row. They ask now, and opening a row can be remembered. `h2` wanted a click on a box in a page to run, where nothing has to commit it. It asks now. All of this the fifth review showed to be wrong.
- `h4` has a field in its form now, and `h7` a chosen row in its list, since that is what makes "Cancel" and a click on a row harmless.
- `h24`, a page with a thousand Cancels, wanted all of them to ask. Under "Do you want to pay?" a click on one runs now. Escape still asks. What the test is about, the time it takes, is as it was.

**What the author tried afterwards**, on the second guard. `tests/attack/again.rs` has what is about "don't ask again".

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

**The sixth again**, on the guard after its findings were fixed: is each rule closed, or only the example? 35 more tests, in `crates/engine/tests/attack_seventh.rs` and the folder beside it. Eight held. **27 fail and are open**: 25 ways past or questions that leave something out, and two needless questions.

## Same reach, same verdict

`crates/engine/tests/reach.rs` draws windows at random and tries every way to the same thing: a click, `open`, Return, Space, the window's default button, a menu and its keys. The verdict has to be the same, down to the habit. Return is never judged milder than a click on the button it would press, wherever the cursor is. And a name that nobody has listed asks whichever way it is used.

## Large windows

Judging a step in a page of 2,000 controls took 19 to 33 ms in a release build on an M-series Mac in use, and 2 to 4 ms in one of 200. `crates/engine/tests/large.rs` prints the times.

A step that needs the front is judged before the front is borrowed. In front the window is read again, and judged again only if it has changed. That begins only if there is twice the time that judging took before; otherwise nothing is done and the front goes back.

## What was decided

- **A link asks unless it is known**, like a button. In a page nothing can be remembered, because every site's buttons come from the same browser.
- **"OK" where the window says nothing asks each time.** Nobody can tell what it agrees to.
- **Return in an ordinary field asks**, except in a search field and where it begins a new line. It may send the form.
- **In an app's own window "Apply" is enough** for a choice to run, without a Cancel beside it. "Save" isn't. A page needs a dialog with both, since a button elsewhere on it can be about anything.
- **Ctrl+C and Ctrl+Z ask in a large field that isn't known to be for writing in.** It may be a terminal, where they end what runs.
- **What is remembered holds for the same window only**: with the same title and headings, and in a small one the same words. Allowed for one invoice, a button asks for the next.
- **A sum of money in a list row is no warning.** It is what is for sale. In a question it is told, and a job needs to cover it.

## What it can't do

- **An app can lie.** A harmful button called "Settings" runs, and so does a choice beside an "Apply" that does nothing.
- **A terminal in an editor is a text field to thirdhand.** Typing in it runs. Return asks.
- **What is only a picture can't be read.** The question says that there is one beside the button.
- **A list row with more than four words is content**, whatever it says. A page that makes such a row act on a click gets it unasked.
- **A row in a list that shows its selection is only chosen by a click.** An app where that already does something gets it unasked.
- **Showing a native list of options isn't judged**, only choosing from it. In a page showing it is judged too.
- **Replacing the text in a field is writing**, also where the field is a long document.
- **A link typed into a message can fetch a preview**, which tells the other side that it was typed.
- **A pop-up can ask three times**: for its button, for what is chosen, and for the button that commits.
- Return presses the window's default button. If the app changes that in the milliseconds between the last look and the key, the new one is pressed.
- What is remembered is remembered by name. If an update gives a button another meaning and the same name, it runs. The person can look through what they allowed and take it back: the text to keep is readable.
- A folder can't be told from a file, so opening one in a file manager asks.
