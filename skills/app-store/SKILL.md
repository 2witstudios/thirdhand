---
name: app-store
description: Use when the person wants an iPhone, iPad or Mac app's version filled in on App Store Connect - what's new, description, keywords, categories, screenshots, age rating, build, TestFlight groups, release timing - or checked against what they decided. Works from a written brief, through Apple's API. Doesn't build, upload or submit yet.
---

# App Store

You write the brief with the person and decide what to do next. The tool `app-store` does the exact work: it checks the brief, tells Apple, reads everything back and compares it. It never makes up a value.

## Rules

1. **Never guess.** What the person hasn't said goes to them as a question. You may draft texts; they approve the words. Age, encryption and privacy are legal answers: only the person gives them.
2. **Never see a secret.** The brief holds the names of secrets. Don't ask for a key or password in the chat, open a `.p8` file, or print the environment. If one appears in the chat, tell the person to revoke it.
3. **One app.** The tool touches only the app whose bundle ID the brief names. Don't get around a refusal with `curl` or another tool.
4. **Don't sign in to Apple's website, and don't submit.** For what the API can't do, say exactly which page and which button. The person clicks.
5. **Only the tool's last line is proof.** "All … as the brief says, read back from Apple" with exit code 0. Anything else isn't done, and you say what is open.

## Once: the key

The person does this, and you tell them how:

1. App Store Connect, Users and Access, Integrations: make a key with the role **App Manager**. The `.p8` file can be downloaded once. A team key reaches every app of the account; an individual key only its user's apps.
2. In their own terminal, from this repository's folder, with their file's path:

   ```sh
   cargo build --release -p app-store
   ASC_KEY="$(cat AuthKey_XXXX.p8)" pu tool add app-store --program --env ASC_KEY --time-limit 3600 -- "$PWD/target/release/app-store"
   ```

   PurePoint keeps the key and gives it to the tool alone. For an app that asks to sign in, add `--env DEMO_NAME --env DEMO_PASSWORD`; it asks for their values.

3. The key's ID and the issuer ID go into the brief. They aren't secret.

## Each version

1. **Brief.** Copy [brief.toml](brief.toml) next to the app's pictures, outside any public repository: it holds a name, an email address and a phone number. Fill in what the person said and what the project says for certain, such as the bundle ID. Leave the rest open.
2. **`app-store check <full path>/brief.toml`** sends nothing. It answers with every open question at once, except that a part begun without one of its required lines has to be mended first. Ask the person all of them together, write the answers, and check again.
3. **`app-store compare …`** shows what Apple has beside the brief, and changes nothing. Lines with `then` come after the others: before the version exists, they are measured against the one before it. It may add questions that only Apple's side shows: a language the brief doesn't mention, a picture of the wrong size. Show the person what will change, and get a yes.
   TestFlight groups come last, and their testers get the build at once.
4. **`app-store fill …`** writes what differs, waits for Apple, and reads all of it back.
5. **Report** what was written, what differs and what is open. Then what the tool can't see, below.

| Ends with | Means | Do |
|---|---|---|
| 0 | All as the brief says, read back | Report it |
| 1 | Something differs, is missing or was refused | Read the lines. A build that isn't there has to be uploaded; the rest is done meanwhile |
| 2 | Questions | Ask the person |
| 3 | Nobody knows whether the last write arrived | Run the same command again: it looks first. Never do the step another way |
| 4 | Only the person can go on | Pass on what it says: an agreement, the key, its role, a missing app record |

Running `fill` again is safe at any time. It changes only what differs.

## What to know

- `leave` names parts to keep as Apple has them. That is an answer too, so it comes from the person.
- iPhone/iPad and Mac are two versions, so two briefs.
- The first version has no `whats_new` and no `phased`.
- Texts are compared word for word. Only empty lines and spaces around a store text or the review notes are dropped.
- Pictures: PNG or JPEG without transparency, in exactly one of the slot's sizes. The tool reads the slots and sizes from Apple and lists them when one doesn't fit.
- An empty list for a slot takes its pictures out. A slot that isn't mentioned is a question.
- A version that waits for review or is in review can't be changed. The tool says so and changes nothing.
- One refusal by Apple doesn't stop the rest. The refused lines are said and stay open.
- TestFlight groups that have the build and aren't in the brief are neither changed nor mentioned.
- Groups of testers from outside need Apple's beta review the first time. The tool doesn't ask for it.

## What it doesn't do

- **Only on Apple's website, by the person:** the app record (Apps, +, New App), App Privacy answers (App Privacy, Publish), agreements, tax and bank, EU trader status, and App Review's messages. Ask the person to confirm that the privacy answers are published and still true; the API can't show it.
- **Not in this tool:** price, countries, content rights, accessibility answers, in-app purchases, review attachments, creating TestFlight groups or removing a language. If a version needs one, say so.
- **Not yet:** building and uploading, submitting, and answering a rejection.
