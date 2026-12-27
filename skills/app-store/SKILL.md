---
name: app-store
description: Use when the person wants an iPhone, iPad or Mac app's version built, uploaded, filled in on App Store Connect and submitted for review - archive, signing, upload, what's new, description, keywords, categories, screenshots, age rating, build, TestFlight groups, release timing, price, countries, content rights - or checked against what they decided. Works from a written brief, through Xcode and Apple's API.
---

# App Store

You write the brief with the person and decide what to do next. The tool `app-store` does the exact work: it checks the brief, tells Apple, reads everything back and compares it. It never makes up a value.

## Rules

1. **Never guess.** What the person hasn't said goes to them as a question. You may draft texts; they approve the words. Age, encryption, privacy and content rights are legal answers: only the person gives them.
2. **Never see a secret.** The brief holds the names of secrets. Don't ask for a key or password in the chat, open a `.p8` file, or print the environment. If one appears in the chat, tell the person to revoke it.
3. **One app.** The tool touches only the app whose bundle ID the brief names. Don't get around a refusal with `curl` or another tool.
4. **Don't sign in to Apple's website, and submit only with the tool.** For what the API can't do, say exactly which page and which button. The person clicks.
5. **Only the tool's last line is proof.** With exit code 0: "All … as the brief says, read back from Apple" for the version, "… at Apple and processed" for an upload, "Submitted: … at Apple" for a submission. Anything else isn't done, and you say what is open.

## Once: the key

The person does this, and you tell them how:

1. App Store Connect, Users and Access, Integrations: make a key with the role **App Manager**. The `.p8` file can be downloaded once. A team key reaches every app of the account; an individual key only its user's apps.
2. In their own terminal, from this repository's folder, with their file's path:

   ```sh
   cargo build --release -p app-store
   ASC_KEY="$(cat AuthKey_XXXX.p8)" pu tool add app-store --program --env ASC_KEY --time-limit 3600 -- "$PWD/target/release/app-store"
   ```

   PurePoint keeps the key and gives it to the tool alone. For `signing = "cloud"` the tool has to pass it on to Xcode, as a file that is deleted when the build ends. The project's own build scripts run as the person and could read it meanwhile, so build only projects the person trusts. For an app that asks to sign in, add `--env DEMO_NAME --env DEMO_PASSWORD`; it asks for their values.

3. The key's ID and the issuer ID go into the brief. They aren't secret.

Before they do it, tell the person this, in these words or plainer ones:

> With this key, an agent that has the tool can fill in a version, give a build to testers, upload, and change the price and the countries, and submit for review, all without you. I am told to ask you first, but nothing makes an agent ask. The code that `store` and `submit` want isn't your yes either: an agent can get it and use it in the same minute. It only makes sure that what is done is what was named. So add the tool only where you trust every agent that gets it, and take it away again when the version is done.

## Each version

1. **Brief.** Copy [brief.toml](brief.toml) next to the app's pictures, outside any public repository: it holds a name, an email address and a phone number. Fill in what the person said and what the project says for certain, such as the bundle ID. Leave the rest open.
2. **`app-store check <full path>/brief.toml`** sends nothing. It doesn't look at `[project]`, which `build` checks itself. It answers with every open question at once, except that a part begun without one of its required lines has to be mended first. Ask the person all of them together, write the answers, and check again.
3. **`app-store compare …`** shows what Apple has beside the brief, and changes nothing. Lines with `then` come after the others: before the version exists, they are measured against the one before it. It may add questions that only Apple's side shows: a language the brief doesn't mention, a picture of the wrong size. Show the person what will change, and get a yes.
   TestFlight groups come last, and their testers get the build at once.
4. **`app-store fill …`** writes what differs, waits for Apple, and reads all of it back.
5. **Report** what was written, what differs and what is open. Then what the tool can't see, below.

| Ends with | Means | Do |
|---|---|---|
| 0 | All as the brief says, read back | Report it |
| 1 | Something differs, waits for a yes to `store` or `submit`, is missing, failed or was refused | Read the lines. A build that isn't there has to be uploaded; the rest is done meanwhile |
| 2 | Questions | Ask the person |
| 3 | Nobody knows whether the last write arrived | Run the same command again: it looks first. Never do the step another way |
| 4 | Only the person can go on | Pass on what it says: an agreement, the key, its role, a missing app record |

Running `fill` again is safe at any time. It changes only what differs.

## Price, countries, content rights

They belong to the whole app, and on an app that is on the store a change reaches people at once, without a review. So `fill` never writes them: it only says `store` with what differs. A first submission needs all three; for an update, `leave` them unless the person asked for a change.

1. **`app-store store …`** changes nothing. It names each change and ends with a code that stands for exactly these.
2. Show the person **every** line, not a summary, and say whether the app is on the store. Get a yes to them. A yes to the brief or to `fill` isn't one.
3. **`app-store store <full path>/brief.toml <code>`** makes these changes and reads them back. If anything has changed since, it refuses and shows the new list: ask again. Never run it with a new code without a new yes.

After exit code 3 it isn't known whether the last change arrived. Run `store` without a code, show what is still named, and get a yes to the new code. A `waiting` line about a country means that it is chosen and Apple still doesn't offer the app there: say why, in its words.

It sets one price in one country, and Apple works out the others. If Apple has planned prices or prices of single countries, it asks instead of deleting them. A paid app also needs the Paid Apps agreement, which only the person can sign.

## The build

Skip this when Apple already has the build. The brief needs `[project]` and a build number for it.

1. **Where.** On a Mac with Xcode, and never on one where the app itself is running: a build can replace it. PurePoint's own Mac app is therefore built in CI or on another Mac, never where its daemon runs. The tool refuses when it sees the app running; you make sure of the rest.
2. **`app-store build …`** archives, checks that the archive holds the brief's app, version and build number, and exports it signed for the store. It changes nothing in the project: version and number are given to Xcode for this build only. The result is in `made/` beside the brief.
3. **When it fails**, lines with `problem` name what is wrong with the signing and who can mend it. Lines with `xcode` are Xcode's own errors: mend the code and build again.
   - `signing = "cloud"` mends most of it: Xcode makes the profiles, and Apple keeps the certificate. Say to the person first that it can add a certificate, a bundle ID and profiles to their account. If Apple says the key may not, the Account Holder or an Admin has to allow it.
   - Never revoke a certificate or delete a profile to make room. The person decides that.
4. **`app-store upload …`** first looks whether Apple has this build. Then it sends it once and stays until Apple has processed it, which can take an hour. Get a yes before: a build number can be used only once.
   - Exit code 4 and "can't be told": the build is there, but nothing shows it is the one built here. Ask the person before `fill`.
   - After exit code 3, wait ten minutes and run it again. It looks first, and only a complete upload uses up the number.
   - "Another package than the one here": Apple has an older build of this number. Ask for a higher number; don't fill in the old one.
   - A build made on another Mac: bring its `made/` folder next to the brief, and upload from here. The tool checks that it is the brief's and unchanged.
5. Then fill in the version, as above. `fill` attaches the build.

## Submitting

Only when `fill` and `store` end with 0.

1. **`app-store submit …`** changes nothing. It compares the whole brief with Apple once more, names the app, version, build and when it goes out, and ends with a code. If anything differs, there is no code.
2. Ask the person whether the App Privacy answers are published and still true, because the tool can't see them. Then show them every `submit` line and get a yes to submitting. A yes to the brief isn't one.
3. **`app-store submit <full path>/brief.toml <code>`** submits exactly that, once. It makes a draft, puts the version in, compares everything again, and only then sends it. Then it waits for Apple's status and compares once more.
4. Report the last line as it is: Apple's status, the build, the submission's ID and the time. Only exit code 0 means that App Review has what the brief says. "Submitted" with exit code 1 means that it has something else: say what differs, and let the person decide whether to take it back.

After exit code 3, or if it was interrupted anywhere, run it again **with the same code**, unless the person took the version out of the draft or back from review meanwhile: then ask first. It looks first and goes on from what Apple shows, so it doesn't make a second submission. The code no longer fits once the brief, the build or the release timing changes, or anything was submitted: ask the person again.

- A version that was submitted before is said with Apple's status, and nothing is sent.
- After a rejection it stops with 4. The person reads the message on App Store Connect.
- A version in a draft can't be filled in by this tool. The person takes it out on App Store Connect, under App Review. Then `fill` can go on.
- A draft that also holds other things, such as an in-app event, is the person's to submit.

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
- **Not in this tool:** prices planned for later or for single countries, pre-orders, accessibility answers, in-app purchases, review attachments, creating TestFlight groups or removing a language. If a version needs one, say so.
- **Not yet:** answering a rejection, and submitting again after one.
