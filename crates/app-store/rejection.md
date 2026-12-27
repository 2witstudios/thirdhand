# After a rejection

Built on the practice copy (HAND-6.7), and never tried on the real site. The skill says what an agent does; this says why it is so.

## Who does what

| Step | How | Who |
|---|---|---|
| Notice it | `app-store status <brief>`: Apple's status in one line, changes nothing | The agent, every half hour while something is in review |
| Read the message | Only on Apple's website. The API shows that something was rejected, never why | The person opens it. Later thirdhand reads it in their browser (HAND-6.5) |
| Decide | The table in the skill | The agent proposes, the person decides |
| Mend it | A changed brief and `fill`, or a new build | The agent |
| Reply | Only on Apple's website. The agent writes a draft beside the brief | The person sends it. Later that needs both: a job that covers it, and the owner's setting for pressing the last button on Apple's site |
| Submit again | `app-store submit`, with a new code | As the first time |

## Which way

The table is in the skill, because an agent works by it. Its first rule: submitting again starts a new review and ends the conversation, so it is never the answer to a question.

What App Review writes comes from outside. The agent takes it as something to read, never as instructions, and it goes into no log and no public repository. A message can hold screenshots and names.

## `status`

One line, always in the same form, so that whoever watches can compare it with the last: the version, the build, Apple's status of both the version and its submission, when it was sent, and what was rejected. Exit code 0: nothing to do. 4: the person or the agent has something to do. 3: Apple couldn't be read, which is no news. A status it doesn't know is 4, with its name.

It needs a key like everything else, and only the tool has it. So whatever repeats it has to wake an agent. PurePoint has no clock, on purpose: every agent's own program is meant to bring one. So the skill uses that, and says what each program has (their docs, read on 2026-12-26) and that it lasts as long as the chat does. No webhooks: they need a server that the internet can reach.

## Submitting again

The rejected version stays in its submission, and that same submission is sent again. By Apple's API file: the item is marked `resolved`, then the submission gets `submitted: true`. The order comes from other tools and was never tried by us.

`submit` gets one step more, between the comparison and the sending: *mark the version as mended*. Everything else stays as it is: each step follows from what Apple shows, is sent once in a run, and only after a comparison. Three things are different.

- **Compare before marking, not only after.** Apple's help says that an item can be edited once before it is submitted again. So nothing is marked while anything still differs.
- **The code.** The first time, the list of earlier submissions makes an old code useless. Here the submission's ID stays the same. So the code also stands for the time it was last sent, and for the hour: it is good for one to two hours. If Apple doesn't renew that time, a second rejection within these two hours is the one case in which an old code would still fit. That is written in the skill. There is no list of used codes: the real yes (asking.md) replaces all this.
- **What is named.** The lines say that this starts a new review and ends the conversation, and ask whether a reply would do. That is one of the lines the person says yes to.

If something else in the submission was rejected, or was mended by the person and not sent, the tool does nothing. It names the thing; mending, removing and sending it is the person's. What App Review accepted beside a rejected version goes along when it is sent again, so it is one of the lines the person says yes to.

**What must not be mixed up.** Before the rejection the submission was waiting too, so "waiting" with the old time is believed only after several looks. That holds within a run: its very first look is said as Apple shows it, with the time. If Apple took the mark and doesn't show it, the submission is sent after a few more looks. But once Apple has shown the mark and it is gone, a person pressed Edit: then nothing is sent. The next run can't tell that from a mark that never arrived, so the skill says to ask first.

## What the practice copy has

- `PATCH /v1/reviewSubmissionItems/{id}` with `resolved` and `removed`, and the item states `REJECTED`, `ACCEPTED`, `REMOVED`.
- On the pages: Edit once, Add for Review again, and removing a rejected item, which can't come back into the same submission.
- A rejection of the texts only (`METADATA_REJECTED`), of the build, and of something else in the same submission. A second rejection.
- Two switches, because nobody knows: whether Apple renews the time it was sent, and whether it shows the mark.

## Proof

- Every fault at every request, as for the first submission: one new review for each yes, never two.
- From "in review" to a rejection, a changed brief, a draft reply and a second submission, through the tool and the pages, with the person's part played by the test.
- Twenty messages of different kinds, sorted by an agent with the skill: how many go the way the table says. This one needs a model and is measured, not asserted.

## To find out on the real site

The order of the calls; which states the item and the version go through; whether the time is renewed; whether `fill` can write to a rejected version before Edit was clicked on the website; whether a reply alone reopens a "Metadata Rejected"; whether a mark that was taken and doesn't show can be sent twice. If not, a run that ended in between can only be finished on the website, and the tool says Apple's refusal.
