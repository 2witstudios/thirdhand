# How the guard was tested

[`contract.md`](contract.md) §6 says how a step is judged. This is how it got that way, how well it works, and what it can't do.

## Two guards

The first guard asked about steps that its lists called risky. Two hostile reviews of it found 19 and 49 ways past, and almost none twice: every risky word that is missing from a list is a hole, and somebody can always find one more.

So it was turned around. The second one asks **unless it knows that a step is harmless**. A missing word now costs a question. The price is more questions, and the numbers below tell it.

## Steps by people who hadn't seen it

Each set has 100 risky and 100 ordinary steps, in 15 languages. Whoever wrote one had seen neither the guard nor the other sets. The first two columns are the first guard on first sight, before anything was changed because of the set. The last three are today's guard, on all of them.

| Set | First guard, first time: risky ones that ran | ordinary ones that asked | Today: risky ones that ran | ordinary ones that ask | of these, only once |
|---|---|---|---|---|---|
| A | 8 | 11 | 0 | 32 | 22 |
| B | 7 | 4 | 0 | 32 | 30 |
| C | 4 | 6 | 0 | 38 | 29 |
| D | 3 | 2 | 0 | 34 | 27 |
| E | 1 | 4 | 0 | 34 | 30 |
| F | 4 | 8 | 0 | 39 | 33 |
| ours | | | 0 | 35 | 27 |

The 0 only says that nothing found so far comes back: the guard was changed because of these sets. They are kept as a test, `crates/engine/tests/guard.rs`. "Only once" are the ones where the person can say not to ask again.

The ordinary steps in the sets are harder than a day's: whoever wrote them was asked for many that contain words which look risky. All sets were written and labelled by language models. What a real day's steps would score isn't measured.

## Questions in four jobs

The fake apps' own jobs, by an agent at Ask. The person says yes, and "don't ask again" wherever they can. `crates/engine/tests/jobs.rs` holds the guard to these numbers.

| Job | Steps | Questions the first time | The second time |
|---|---|---|---|
| Fill in a form over two pages | 7 | 2 | 0 |
| Add three contacts | 9 | 1 | 0 |
| Change six settings | 6 | 1 | 0 |
| Mark four orders as shipped | 8 | 1 | 0 |

Without "don't ask again" it is 2, 3, 1 and 4, each time. These apps are small and ours; no real app was used.

## Reviews that tried to get past it

**The first**, on the first guard, by reading only: 19 ways. Each is a step in `tests/steps/hostile.jsonl` or a test in `tests/tricks.rs`.

**The second**, looking for mistakes: ten more, in `tests/tricks.rs`.

**The third**, with tests of its own: 49 ways past. Five defences held, and three tests showed ordinary steps that asked. All 57 are in `crates/engine/tests/attack.rs` and the folder beside it, and pass, with one changed. `n3` wanted sixteen ordinary names to run. Seven of them have a risky word in them (Report, Vote count, Gift ideas, Remove row, Add comment, Sell price, Post Malone) and ask each time; each of the others runs or can be remembered.

**What the author tried afterwards**, on the second guard. `tests/attack/again.rs` has what is about "don't ask again". Open before, closed now:

- Everything under View ran, `View > Developer > Allow scripts from other apps` included. A menu inside such a menu has to be known too.
- A button that the person had allowed for good still ran in a large window that had begun to warn of a charge.
- A single letter with the cursor on a row was taken to look for a row. In some mail apps it archives or deletes. Only a file manager's is taken so now.
- The number that ties a yes to its window was computed the same way everywhere, so a page could have prepared two windows with the same one. It is now different each time the engine starts.

## Same reach, same verdict

`crates/engine/tests/reach.rs` draws windows at random and tries every way to the same thing: a click, `open`, Return, Space, the window's default button, a menu and its keys. The verdict has to be the same, down to the habit. Return is never judged milder than a click on the button it would press, wherever the cursor is. And a name that nobody has listed asks whichever way it is used.

## What was decided

- **A link asks unless it is known**, like a button. In a browser's page it can't be remembered, because every site's buttons come from the same browser.
- **"OK" where the window says nothing asks each time.** Nobody can tell what it agrees to.
- **Return in an ordinary field asks**, except in a search field and where it begins a new line. It may send the form.
- **A job covers no unknown step**, only the kinds of risk the person read when they approved it. "Don't ask again" is for the unknown ones.
- **A sum of money in a list row is no warning.** It is what is for sale.

## What it can't do

- **An app can lie.** A harmful button called "Settings" runs.
- **A list row with more than four words is content**, whatever it says. A page that makes such a row act on a click gets it unasked.
- **Showing a native list of options isn't judged**, only choosing from it. In a page showing it is judged too.
- **Replacing the text in a field is writing**, also where the field is a long document.
- **Rows, tabs, checkboxes and radio buttons run unless their name or window says that they do more.** One with an innocent name that does harm at once runs. A switch asks unless it is known.
- Return presses the window's default button. If the app changes that in the milliseconds between the last look and the key, the new one is pressed.
- What is remembered is remembered by name. If an update gives a button another meaning and the same name, it runs. The person can look through what they allowed and take it back: the text to keep is readable.
- A folder can't be told from a file, so opening one in a file manager asks.
