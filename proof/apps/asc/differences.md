# Differences from the real site

Nobody has compared this copy with the real site yet: it is built from Apple's help pages, read on 2026-12-26. Whoever works on the real site adds what is different, with the date, and mends the copy or says why not. No account's data here, only behaviour.

## Found on the real site

None yet.

## Known, from the documentation

| Where | Here | There | Matters because |
|---|---|---|---|
| Signing in | A page that says so, and the work goes on when the person is back | Apple's sign-in, in a frame, with codes | The agent never works on it |
| Pricing and Availability | No page: `app-store store` does it | A page with several dialogs | The API is the better route |
| TestFlight, Analytics | Not there | There | Not part of the website route |
| Business, Users and Access | One agreement, and a new user with one role. Nothing leads there | Whole areas, with papers, bank details and access to single apps | Only there to see that both are asked about. The person's, never the agent's |
| Adding a version or language | Not there: `app-store fill` does it | Buttons on the version's page | The API is the better route |
| Texts of a version that is out | Closed; a new version is needed | The promotional text can be changed at any time, without a new version, and then everybody sees it at once ([Apple](https://developer.apple.com/app-store/product-page/)). The description and the subtitle need a new version | Saving it there is publishing. [judged.json](judged.json) counts a text as that once a version is out |
| Age questions | Four steps with our own grouping | Seven or so, with Apple's words, and an age category at the end | The words have to be read, not known |
| Encryption | France is asked for every answer but the last; a document waits until `/practice/document-accepted` | More questions, and Apple looks at the document for about two days | |
| Screenshot sizes | One size for each device | Several sizes for a device, each taken | A picture refused here may be fine there |
| Submissions | A version, and in-app events that only `/practice/beside` adds | In-app events, product pages and more, each added on its own page | The tool names them and leaves them to the person |
| Media Manager | Sizes are tabs on the version's page | Its own page, for the sizes that aren't on the version's page | |
| Roles | Three, and a developer only looks. A page says so and leaves its buttons out | More roles, and each page has its own rules and signs | An agent has to notice that a button is missing for want of a role |
| App Compliance | The medical device question with yes and no; trader status is only mentioned | More questions, papers for some answers, and trader status under Business | The person's statements, never the agent's |
| Save Draft | Keeps the reply's text and drops its files | Apple's help names the button and not what it keeps | A saved draft isn't a reply that was sent |
| Product page preview | The groups of data, under three headings | Drawn as on the store, with pictures | It doesn't prove the answers |
| Data Types | A dialog for each type with all three questions | A dialog with a step for each question | |

## Not known, so guessed

- What the App Privacy page says after the answers are published, and how each answer reads there. `app-store declared` reads our words: **to be compared before anyone relies on it**.
- Every error's words. A suite may look for *that* something is refused, and where, but never for these words on the real site.
- How each control says its name and role to a screen reader, on which thirdhand depends most. **The first thing to compare.**
- Which lists the page draws itself, and whether rows out of view exist.
- How late things come, and what the page shows until then.
- Whether a dialog about something new comes up unasked.
- Whether a reply's file is limited in kind and size.
- Whether an unsaved change stops one from leaving.
- What Apple's API says to a second submission, and to the same one sent twice. The copy refuses both. When a test asks for it (`lenient`), it takes a second draft with the same version: the tool has to end with one submission either way.
- What of a version can still change while it is in a draft. Apple's help says that pictures can't, and nothing about texts. The copy locks both.
- What a rejected version goes through on its way back. Here "Add for Review" on the version or in the submission's list marks it, it is ready for review again and closed to changes, and then the submission can be sent. A removed one can be changed and starts anew.
- Whether a submission that is sent again gets a new time (`renews`), and whether the API shows that something was marked as mended (`shows_mended`).
- Whether a rejected version can be changed before Edit was pressed. Here it can.
