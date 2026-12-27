//! Submits the version for review, once.
//!
//! Nothing about a submission is kept here. Each step is the one that what Apple shows asks for, so a run that ended
//! anywhere is finished by the next one. No step is sent twice in one run, and none before a look at Apple. The code
//! stands for the brief, the build, when it goes out and all that was submitted before, so it is good for one
//! submission: when that one was rejected or taken back, the old code no longer fits. Like `store`'s, it isn't a
//! person's yes.
//!
//! A version that was rejected goes again in the submission it is in, which keeps its ID. So that code also stands for
//! the time the submission was last sent, and for the hour: it is good for one to two hours. If Apple doesn't renew
//! that time, a second rejection within these hours is the one case in which an old code still fits.
//!
//! In a draft, Apple locks the pictures of a version and perhaps not its texts. So everything is compared again right
//! before it is sent, and once more afterwards: what changed in between is said, never kept quiet.

use std::thread::sleep;

use serde_json::{Value, json};

use crate::apple::Apple;
use crate::look::{IN_A_DRAFT, Ready, id, look};
use crate::person::{self, Yes};
use crate::plan::{Plan, link};
use crate::shop;
use crate::stand::{Next, Stand, Step, date, stand, state};
use crate::trouble::Trouble;

/// How often to look for what Apple doesn't show yet, more and more slowly: about ten minutes in all.
const LOOKS: u32 = 30;
/// How often to look before a refusal is believed. Someone else may have taken that step, and it shows late.
const DOUBTS: u32 = 8;

/// How the steps ended.
enum End {
    /// It is submitted, or review is even behind it.
    Over(Stand),
    /// Not submitted: this isn't as the brief says any more. And whether the version is closed to changes.
    Differs(Plan, bool),
    /// Someone did something else meanwhile. What this run did, and what came between.
    Changed(String),
}

/// Names what would be submitted, with a code for it. With that code, submits it and stays until Apple shows it.
pub(crate) fn submit(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    text: &str,
    yes: Yes<'_>,
    now: u64,
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    let release = &ready.brief.release;
    let Some(build) = &release.build else {
        return Ok(crate::questions(&["release.build: which build should be submitted?".to_owned()], say));
    };
    let stand = stand(apple, app, &ready.brief)?;
    if matches!(stand.next, Next::Submitted(_) | Next::Past) {
        return over(apple, app, ready, &stand, &[], say);
    }
    let plan = compare(apple, app, ready)?;
    let ends = crate::report(&plan, 0, say);
    if !plan.done() {
        if closed(&stand) {
            say(IN_A_DRAFT);
        }
        return Ok(ends);
    }
    let code_in = |hour: u64, stand: &Stand| {
        let marks = ready.files.values().map(|f| f.mark.clone());
        let lines = [id(app), id(&stand.version), build, text].map(str::to_owned);
        let again = stand.again.then(|| format!("again {hour}")).into_iter().chain(stand.beside.clone());
        let lines = lines.into_iter().chain([goes_out(&stand.version)]).chain(marks);
        shop::code(lines.chain(stand.sent.clone()).chain(again))
    };
    let hour = now / 3600;
    let given = |code: Option<&str>| {
        [hour, hour.saturating_sub(1)].into_iter().find(|h| code == Some(&code_in(*h, &stand)))
    };
    // The hour that the given code is from. A yes is for what was just compared, and `go` holds to that.
    let from = match (yes, &stand.next) {
        (Yes::Code(code), _) => given(code),
        (Yes::Person(_), Next::Wait(_)) => None,
        (Yes::Person(person), _) => {
            person.agrees(&[question(ready, &stand)])?;
            Some(hour)
        }
    };
    let code_of = |stand: &Stand| code_in(from.unwrap_or(hour), stand);
    let ours = code_of(&stand);
    if from.is_none() {
        // What Apple shows doesn't fit together, so nobody can say what a code would stand for.
        if let Next::Wait(what) = &stand.next {
            return Err(Trouble::Failed(format!("{what}. Look again in some minutes")));
        }
        let name = person::name(&ready.brief);
        say(&format!("submit  {name}, for {}. {}", ready.brief.app.platform, goes_out(&stand.version)));
        if state(&stand.version) == "DEVELOPER_REJECTED" {
            say("submit  This version was submitted before and taken back");
        }
        if stand.again {
            say(
                "submit  App Review rejected this version. Sending it again starts a new review and ends the \
                 conversation about the last one. If they only asked something, a reply on App Store Connect is enough",
            );
        }
        for other in &stand.beside {
            say(&format!("submit  With it goes what App Review accepted: {other}"));
        }
        say("submit  What this tool can't see: whether the App Privacy answers are published and still true");
        if matches!(yes, Yes::Code(Some(_))) {
            say(
                "Not submitted. The code is for something else: the brief, the build, the release or the submissions \
                 changed, or it is too old.",
            );
        }
        let until = if stand.again { ", within the hour" } else { "" };
        say(&format!("code    {ours}   submits exactly this, once{until}"));
        return Ok(1);
    }
    apple.may_submit();
    match go(apple, app, ready, (&ours, &code_of), &stand, say)? {
        End::Over(now) => over(apple, app, ready, &now, &stand.beside, say),
        End::Differs(plan, closed) => {
            let ends = crate::report(&plan, apple.writes(), say);
            let how = if closed { IN_A_DRAFT } else { "" };
            say(format!("Not submitted: this changed after it was compared. {how}").trim_end());
            Ok(ends)
        }
        End::Changed(what) => {
            say(&format!("{what}. Don't use this code again before the person has said yes again."));
            Ok(1)
        }
    }
}

/// Whether the version is in a submission that can be sent.
fn held(stand: &Stand) -> bool {
    matches!(stand.next, Next::Step(Step::Mend(..) | Step::Submit(_)))
}

/// What the person says yes to. All of it, or it isn't asked.
fn question(ready: &Ready, stand: &Stand) -> String {
    let (name, platform) = (person::name(&ready.brief), &ready.brief.app.platform);
    let again = if stand.again {
        " App Review rejected it: this starts a new review and ends the conversation about the last one."
    } else {
        ""
    };
    let with = &stand.beside;
    let with = if with.is_empty() { String::new() } else { format!(" With it goes: {}.", with.join(", ")) };
    format!("Submit {name} for {platform} to App Review? {}.{again}{with}", goes_out(&stand.version))
}

/// With Apple's build, whatever the brief says.
fn named_as(ready: &Ready, build: &str) -> String {
    format!("{} {} build {build}", ready.brief.app.bundle_id, ready.brief.release.version)
}

/// When it reaches people, as Apple has it: the brief may leave that alone.
fn goes_out(version: &Value) -> String {
    let about = &version["attributes"];
    let date = about["earliestReleaseDate"].as_str().map(|d| format!(", not before {d}")).unwrap_or_default();
    match about["releaseType"].as_str() {
        Some("MANUAL") => "After approval it waits until the person releases it".to_owned(),
        Some("AFTER_APPROVAL") => "It goes out as soon as it is approved".to_owned(),
        Some(other) => format!("After approval it goes out: {other}{date}"),
        None => "Apple doesn't say when it goes out".to_owned(),
    }
}

/// Says how a version stands that was submitted, by this run or before, in Apple's words and with Apple's build. Only
/// one that is as the brief says ends well. `named` is what the person has heard about that is in the submission too.
fn over(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    stand: &Stand,
    named: &[String],
    say: &mut dyn FnMut(&str),
) -> Result<u8, Trouble> {
    let is = format!("{} is {} at Apple.", named_as(ready, &stand.build), state(&stand.version));
    let Next::Submitted(submission) = &stand.next else {
        let same = ready.brief.release.build.as_ref() == Some(&stand.build);
        let but = if same { "" } else { " The brief says another build." };
        say(&format!("{is} It was submitted before.{but}"));
        return Ok(u8::from(!same));
    };
    let at = date(submission).unwrap_or("at a time Apple doesn't show");
    // Put there by someone else between the last look and the submission, or before.
    let more: Vec<&str> = stand.beside.iter().filter(|b| !named.contains(b)).map(String::as_str).collect();
    let slipped = !more.is_empty() && apple.writes() > 0;
    if slipped {
        say(&format!("This went with it and wasn't named before: {}", more.join(", ")));
    }
    let mut proof = format!("Submitted: {is} Submission {}, sent {at}.", id(submission));
    if !more.is_empty() {
        proof += &format!(" In the same submission: {}.", more.join(", "));
    }
    let plan = match compare(apple, app, ready) {
        Ok(plan) => plan,
        Err(e) if apple.writes() > 0 => {
            say(&format!(
                "{proof} Whether all of it is as the brief says couldn't be read. Run it again: {e}"
            ));
            return Ok(3);
        }
        Err(e) => return Err(e),
    };
    if plan.done() {
        say(&proof);
        return Ok(u8::from(slipped));
    }
    crate::report(&plan, apple.writes(), say);
    say(&format!("What App Review has isn't what the brief says. {proof}"));
    Ok(1)
}

/// Takes the steps, until Apple shows that it is submitted or something is in the way. `first` is how it stood when
/// the code was checked.
fn go(
    apple: &Apple<'_>,
    app: &Value,
    ready: &Ready,
    (code, code_of): (&str, &dyn Fn(&Stand) -> String),
    first: &Stand,
    say: &mut dyn FnMut(&str),
) -> Result<End, Trouble> {
    // The steps this run has sent, and Apple's words if it refused the last one.
    let (mut sent, mut refused) = (Vec::<&'static str>::new(), None::<String>);
    // Whether everything was compared since the version is in the draft, or since it was marked as mended. And whether
    // Apple took that mark.
    let (mut compared, mut marked, mut looks) = (false, false, 0);
    // Whether the version was seen in a submission, and whether it was seen marked as mended there. Whoever takes it
    // out or opens it again after that doesn't want it sent.
    let ready_now = |s: &Stand| s.again && matches!(s.next, Next::Step(Step::Submit(_)));
    let (mut inside, mut shown) = (held(first), ready_now(first));
    // How often in a row Apple has shown a submission that may be the one from before the rejection.
    let mut old = 0;
    loop {
        // Whatever ends this after a step was sent, that step may have been the last one.
        let unknown = |e: Trouble| match sent.last() {
            Some(name) => Trouble::Unknown(format!("{name}. After that: {e}")),
            None => e,
        };
        let mut now = stand(apple, app, &ready.brief).map_err(unknown)?;
        inside |= held(&now);
        shown |= ready_now(&now);
        let undone = match now.next {
            Next::Step(Step::Draft | Step::Add(_)) => inside,
            Next::Step(Step::Mend(..)) => shown,
            _ => false,
        };
        // Whoever opened it may change it, and put it back.
        compared &= held(&now) && !undone;
        old = match &now.next {
            Next::Submitted(s) if first.again && date(s) == first.date.as_deref() => old + 1,
            _ => 0,
        };
        // Perhaps Apple doesn't show the mark that it took. Then the submission is what comes next.
        if let Next::Step(Step::Mend(_, submission)) = &now.next
            && marked
            && looks >= DOUBTS
        {
            now.next = Next::Step(Step::Submit(submission.clone()));
        }
        let wait = match &now.next {
            Next::Submitted(_) if (1..DOUBTS).contains(&old) => {
                "Apple shows the time of the submission before".to_owned()
            }
            Next::Submitted(_) | Next::Past => return Ok(End::Over(now)),
            Next::Wait(what) => what.clone(),
            Next::Step(_) if code_of(&now) != code => {
                let did =
                    if gone(&sent) { "This run sent the submission" } else { "This run submitted nothing" };
                return Ok(End::Changed(format!(
                    "{did}, and the version or its submissions have changed: Apple shows it as {}",
                    state(&now.version)
                )));
            }
            Next::Step(_) if undone && looks >= DOUBTS && gone(&sent) && refused.is_some() => {
                return Err(Trouble::Refused(refused.unwrap_or_default()));
            }
            Next::Step(_) if undone => {
                if looks == LOOKS && !gone(&sent) {
                    let what = "This run submitted nothing: someone took the version out of its submission, or opened it again";
                    return Ok(End::Changed(what.to_owned()));
                }
                format!("Apple doesn't show {}", Step::Submit(Value::Null).name())
            }
            Next::Step(step) if sent.contains(&step.name()) => {
                if let Some(e) = refused.take_if(|_| looks >= DOUBTS) {
                    let how = if closed(&now) { format!(". {IN_A_DRAFT}") } else { String::new() };
                    return Err(Trouble::Refused(format!("{e}{how}")));
                }
                format!("Apple doesn't show {}", step.name())
            }
            Next::Step(Step::Mend(..) | Step::Submit(_)) if !compared => {
                let plan = compare(apple, app, ready).map_err(unknown)?;
                if !plan.done() {
                    return Ok(End::Differs(plan, closed(&now)));
                }
                compared = true;
                continue;
            }
            Next::Step(step) => {
                sent.push(step.name());
                (looks, refused) = (0, None);
                match make(apple, app, ready, &now.version, step) {
                    Ok(()) => {
                        marked |= matches!(step, Step::Mend(..));
                        say(&format!("wrote   {}", step.name()));
                    }
                    Err(Trouble::Unknown(e)) => {
                        say(&format!("lost    {}: {e}. Looking at what Apple has", step.name()));
                    }
                    Err(Trouble::Refused(e)) => {
                        say(&format!("refused {}: {e}. Looking at what Apple has", step.name()));
                        refused = Some(e);
                    }
                    Err(e) => return Err(e),
                }
                // Between the mark and the submission it is compared once more.
                compared = false;
                continue;
            }
        };
        looks += 1;
        if looks > LOOKS {
            return Err(if sent.is_empty() { Trouble::Failed(wait) } else { Trouble::Unknown(wait) });
        }
        sleep(apple.pace.look * (1 + looks / 5));
    }
}

/// Whether nothing of the version can be changed now.
fn closed(stand: &Stand) -> bool {
    state(&stand.version) == "READY_FOR_REVIEW"
}

/// Whether the last step was sent, and may have arrived.
fn gone(sent: &[&str]) -> bool {
    sent.contains(&Step::Submit(Value::Null).name())
}

fn make(apple: &Apple<'_>, app: &Value, ready: &Ready, version: &Value, step: &Step) -> Result<(), Trouble> {
    let (method, path, data) = match step {
        Step::Draft => {
            let about = json!({ "platform": ready.brief.app.platform });
            let data = json!({ "type": "reviewSubmissions", "attributes": about,
                "relationships": { "app": { "data": link(app) } } });
            ("POST", "/v1/reviewSubmissions".to_owned(), data)
        }
        Step::Add(draft) => {
            let data = json!({ "type": "reviewSubmissionItems", "relationships": {
                "reviewSubmission": { "data": link(draft) }, "appStoreVersion": { "data": link(version) } } });
            ("POST", "/v1/reviewSubmissionItems".to_owned(), data)
        }
        Step::Mend(item, _) => {
            let mut data = link(item);
            data["attributes"] = json!({ "resolved": true });
            ("PATCH", format!("/v1/reviewSubmissionItems/{}", id(item)), data)
        }
        Step::Submit(draft) => {
            let mut data = link(draft);
            data["attributes"] = json!({ "submitted": true });
            ("PATCH", format!("/v1/reviewSubmissions/{}", id(draft)), data)
        }
    };
    apple.write(method, &path, &json!({ "data": data })).map(drop)
}

/// The whole brief beside what Apple has, whatever state it is in.
fn compare(apple: &Apple<'_>, app: &Value, ready: &Ready) -> Result<Plan, Trouble> {
    let mut plan = look(apple, app, ready)?;
    plan.take_store(shop::look(apple, app, &ready.brief)?);
    Ok(plan)
}
