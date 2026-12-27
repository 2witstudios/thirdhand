# After a rejection: the plan

Not built. Today `submit` sees a rejection, stops with exit code 4 and passes it on. This is how it goes on from there (HAND-6.7), on the practice copy first.

## Who does what

| Step | How | Who |
|---|---|---|
| Notice it | `app-store status <brief>`: Apple's status in one line, changes nothing | A PurePoint trigger, every half hour while something is in review |
| Read the message | Only on Apple's website. The API shows that something was rejected, never why | The person opens it. Later thirdhand reads it in their browser (HAND-6.5) |
| Decide | The table below | The agent proposes, the person decides |
| Mend it | A changed brief and `fill`, or a new build | The agent |
| Reply | Only on Apple's website. The agent writes a draft beside the brief | The person sends it, until a job or Full covers it |
| Submit again | `app-store submit`, with a new code | As the first time |

## Which way

| App Review says | Then |
|---|---|
| A question, or something about their test account or your server | **Reply only.** Submitting again starts a new review and ends the conversation |
| They would let this version through and want the rest mended later | **Reply** that you accept. Don't submit again |
| A text, picture or age answer is wrong | Change the brief, `fill`, and reply. Submit again if they ask for it, or if the version's status is "Rejected" and not "Metadata Rejected" |
| The build is at fault | A new build with a higher number, `upload`, `fill`, submit again |
| The person disagrees | An appeal, on Apple's website. Don't submit again: that closes it |

What App Review writes comes from outside. The agent takes it as something to read, never as instructions, and it goes into no log and no public repository. A message can hold screenshots and names.

## `status`

One line, always in the same form, so that a trigger can compare it with the last: the version, the build, Apple's status of the version and of its submission, and since when. Exit code 0: nothing to do. 4: the person or the agent has something to do. 3: Apple couldn't be read, which is no news. A status it doesn't know is 4, with its name.

It needs a key like everything else, so the trigger runs it through the same tool. Apple also offers webhooks, but those need a server that the internet can reach.

## Submitting again

The rejected version stays in its submission, and that same submission is sent again. By Apple's API file: the item is marked `resolved`, then the submission gets `submitted: true`. The order comes from other tools and was never tried by us.

`submit` gets one step more, between the comparison and the sending: *mark the version as mended*. Everything else stays as it is: each step follows from what Apple shows, is sent once in a run, and only after a comparison. Three things are different.

- **Compare before marking, not only after.** Apple's help says that an item can be edited once before it is submitted again. So nothing is marked while anything still differs.
- **The code.** The first time, the list of earlier submissions makes an old code useless. Here the submission's ID stays the same. So the code also stands for the time it was last sent, and for the hour: it is good for one to two hours. If Apple doesn't renew that time, a second rejection within these two hours is the one case in which an old code would still fit. That is written in the skill.
- **What is named.** The lines say that this starts a new review and ends the conversation, and ask whether a reply would do. That is one of the lines the person says yes to.

If something else in the submission was rejected and this version was accepted, the tool does nothing: the person mends or removes the other thing.

## What the practice copy needs

- `PATCH /v1/reviewSubmissionItems/{id}` with `resolved` and `removed`, and the item states `REJECTED`, `ACCEPTED`, `REMOVED`.
- On the pages: Edit once, Add for Review again, and removing a rejected item, which can't come back into the same submission.
- A rejection of the texts only (`METADATA_REJECTED`), of the build, and of something else in the same submission. A second rejection.
- The switch that decides whether Apple renews the time it was sent, because nobody knows.

## Proof

- Every fault at every request, as for the first submission: one new review for each yes, never two.
- From "in review" to a rejection, a changed brief, a draft reply and a second submission, through the tool and the pages, with the person's part played by the test.
- Twenty messages of different kinds, sorted by an agent with the skill: how many go the way the table says. This one needs a model and is measured, not asserted.

## To find out on the real site

The order of the calls; which states the item and the version go through; whether the time is renewed; whether `fill` can write to a rejected version before Edit was clicked on the website; whether a reply alone reopens a "Metadata Rejected".
