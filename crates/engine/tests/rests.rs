//! A question that nobody answers rests: the app is free meanwhile, and once the person opens it, the step is judged by
//! what is there then.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use common::sleeper::{Sleeper, sleeper};
use common::{Desk, allows, known, step};
use engine::engine::{Call, Engine, Limits, Outcome};
use engine::guard::{Ask, Question, Said};
use engine::rules::{Answer, Caller, Rule, What, Where};
use hands::Role;
use hands::fake::{Does, FakeApp, w};

/// A mail with a text to it, and two other buttons.
fn desk() -> Desk {
    let all = vec![
        w(Role::Window, "Mail"),
        w(Role::Text, "").holds("To Ana"),
        w(Role::Field, "Subject").holds("Lunch"),
        w(Role::Button, "Send").does(vec![Does::Record("sent {3}".into())]),
        w(Role::Button, "Frobnicate").does(vec![Does::Record("frobnicated".into())]),
        w(Role::Button, "Copy").does(vec![Does::Record("copied".into())]),
    ];
    Desk::new(vec![FakeApp::new(1, "Mail", all)])
}

fn does(desk: &Desk, person: &Sleeper<'_>, steps: &[(&str, &str, &str)]) -> Outcome {
    let call = Call { caller: desk.caller.clone(), person, cancelled: &|| false };
    desk.engine.act(&call, "Mail", &steps.iter().map(|s| step(*s)).collect())
}

const SEND: (&str, &str, &str) = ("click", "Send", "");
const ODD: (&str, &str, &str) = ("click", "Frobnicate", "");
const COPY: (&str, &str, &str) = ("click", "Copy", "");

fn text(desk: &Desk, to: &str) {
    desk.fake.world().apps[0].nth(2).unwrap().control.value = to.into();
}

#[test]
fn opened_as_it_was_the_same_is_asked_and_the_list_goes_on() {
    let desk = desk();
    let person = sleeper(&[Said::Once, Said::Rests, Said::Once], |_| {
        assert_eq!(desk.record(), ["frobnicated"], "nothing is done meanwhile");
        Said::Opened
    });
    let out = does(&desk, &person, &[ODD, SEND, COPY]);
    assert!(!out.failed && !out.over, "{}", out.text);
    let all = person.whats();
    assert_eq!((all.len(), &all[1]), (3, &all[2]));
    assert_eq!(desk.record(), ["frobnicated", "sent Lunch", "copied"], "and nothing twice");
}

#[test]
fn what_is_there_now_is_asked_and_the_list_ends_with_that_step() {
    let desk = desk();
    let person = sleeper(&[Said::Rests, Said::Once], |_| {
        text(&desk, "To Ben");
        Said::Opened
    });
    let out = does(&desk, &person, &[SEND, COPY]);
    let asked = person.asked.lock().unwrap();
    assert_eq!(asked.iter().map(|q| q.changed).collect::<Vec<_>>(), [false, true]);
    assert!(asked[1].what.contains("To Ben"), "{asked:?}");
    assert_eq!(desk.record(), ["sent Lunch"]);
    assert!(
        out.failed && out.text.contains("2. not run") && out.text.contains("had changed by then"),
        "{}",
        out.text
    );
}

/// With nothing left in the list there is nothing to say of it.
#[test]
fn the_last_step_ends_no_list() {
    let desk = desk();
    let person = sleeper(&[Said::Rests, Said::Once], |_| {
        text(&desk, "To Ben");
        Said::Opened
    });
    let out = does(&desk, &person, &[SEND]);
    assert!(!out.failed && !out.text.contains("by then"), "{}", out.text);
}

#[test]
fn a_button_that_is_gone_is_asked_about_no_more() {
    let desk = desk();
    let person = sleeper(&[Said::Rests, Said::Once], |_| {
        desk.fake.world().apps[0].nth(4).unwrap().hidden = true;
        Said::Opened
    });
    let out = does(&desk, &person, &[SEND, COPY]);
    assert!(out.failed && out.over && person.whats().len() == 1, "{}", out.text);
    assert!(desk.record().is_empty());
}

/// Whoever opens a question may want to say no, also if a rule allows the step by now. It offers this once alone.
#[test]
fn it_is_asked_also_if_a_rule_allows_it_by_now() {
    for (says, done) in [(Said::No, vec![]), (Said::Once, vec!["sent Lunch", "copied"])] {
        let desk = desk();
        let person = sleeper(&[Said::Rests, says], |_| Said::Opened);
        let mut caller = desk.caller.clone();
        caller.kept.push(allows("send", Some(What::Send), Where::App("test.mail".into())));
        caller.kept.push(allows("unclear", Some(What::Unclear), Where::App("test.mail".into())));
        *person.newest.lock().unwrap() = Some(caller);
        does(&desk, &person, &[SEND, COPY]);
        assert_eq!(desk.record(), done);
        let asked = person.asked.lock().unwrap();
        let q = &asked[1];
        assert_eq!((asked.len(), &q.always, &q.for_job, &q.never), (2, &None, &None, &None));
        assert!(!q.changed && q.each_time.is_some(), "{q:?}");
    }
}

#[test]
fn a_never_from_meanwhile_holds() {
    let desk = desk();
    let person = sleeper(&[Said::Rests, Said::Once], |_| Said::Opened);
    let mut caller = desk.caller.clone();
    let send = allows("no", Some(What::Send), Where::App("test.mail".into()));
    caller.layers[0].rules.push(Rule { answer: Answer::Never, ..send });
    *person.newest.lock().unwrap() = Some(caller);
    let out = does(&desk, &person, &[SEND]);
    assert!(out.failed && person.whats().len() == 1 && desk.record().is_empty(), "{}", out.text);
    assert!(out.over && out.ruled.iter().any(|r| !r.allowed), "{:?}", out.ruled);
}

/// While it rests there is nothing to agree to, whoever says so.
#[test]
fn no_yes_counts_while_it_rests() {
    for said in [Said::Once, Said::Job, Said::Always, Said::No, Said::Nothing, Said::Rests] {
        let desk = desk();
        let person = sleeper(&[Said::Rests, Said::Once], move |_| said);
        let out = does(&desk, &person, &[SEND]);
        assert!(
            out.failed && person.whats().len() == 1 && desk.record().is_empty(),
            "{said:?}: {}",
            out.text
        );
        assert!(!out.over && out.text.contains("[e2] button \"Send\""), "{said:?}: {}", out.text);
    }
}

/// Somebody whose program knows nothing of this.
#[test]
fn who_cannot_wait_has_not_answered() {
    struct Plain;
    impl Ask for Plain {
        fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
            Said::Rests
        }
    }
    let desk = desk();
    let call = Call { caller: desk.caller.clone(), person: &Plain, cancelled: &|| false };
    let out = desk.engine.act(&call, "Mail", &[step(SEND)].into_iter().collect());
    assert!(out.text.contains("didn't answer in time") && desk.record().is_empty(), "{}", out.text);
}

#[test]
fn another_agent_works_in_the_app_meanwhile() {
    let desk = desk();
    let other = sleeper(&[Said::Once], |_| Said::Nothing);
    let person = sleeper(&[Said::Rests, Said::Once], |_| {
        let out = does(&desk, &other, &[("type", "Subject", "Dinner"), ODD]);
        assert!(!out.failed, "{}", out.text);
        Said::Opened
    });
    let out = does(&desk, &person, &[("type", "Subject", "Lunch at one"), SEND, COPY]);
    // It isn't put back to what this agent had written: they see what is there.
    let asked = person.asked.lock().unwrap();
    assert!(asked[1].changed && asked[1].what.contains("Dinner"), "{asked:?}");
    assert_eq!(desk.record(), ["frobnicated", "sent Dinner"], "{}", out.text);
}

/// How far two of them have come.
#[derive(Default)]
struct Word(Mutex<usize>, Condvar);

impl Word {
    fn say(&self, is: usize) {
        *self.0.lock().unwrap() = is;
        self.1.notify_all();
    }

    /// Waits for it, but not for ever: a test that fails has to end.
    fn until(&self, is: usize) {
        let said = self.0.lock().unwrap();
        drop(self.1.wait_timeout_while(said, Duration::from_secs(1), |said| *said < is).unwrap());
    }
}

/// Someone who has the app, with a question to them, from one word to the next.
struct Holds<'a>(&'a Word);

impl Ask for Holds<'_> {
    fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> Said {
        self.0.say(1);
        self.0.until(2);
        Said::Once
    }
}

/// What comes of `SEND` that rested, if another agent has the app when it ends like that, and what the person was told.
fn while_held(ends: Said) -> (Desk, Outcome, Vec<bool>) {
    let mut desk = desk();
    let limits = Limits { turn: Duration::from_millis(40), ..Limits::default() };
    desk.engine = Engine::new(desk.fake.clone(), limits);
    let (told, word) = (Mutex::new(Vec::new()), Word::default());
    let out = std::thread::scope(|all| {
        let (desk, word) = (&desk, &word);
        let person = sleeper(&[Said::Rests, Said::Once], |busy| {
            told.lock().unwrap().push(busy);
            if !busy {
                all.spawn(move || {
                    let call =
                        Call { caller: desk.caller.clone(), person: &Holds(word), cancelled: &|| false };
                    desk.engine.act(&call, "Mail", &[step(ODD)].into_iter().collect())
                });
            }
            if busy {
                word.say(2)
            } else {
                word.until(1)
            }
            ends
        });
        let out = does(desk, &person, &[SEND]);
        word.say(2);
        out
    });
    (desk, out, told.into_inner().unwrap())
}

#[test]
fn opened_while_another_agent_is_at_work_it_rests_on() {
    let (desk, out, told) = while_held(Said::Opened);
    assert!(!out.failed, "{}", out.text);
    assert_eq!((told, desk.record()), (vec![false, true], vec!["frobnicated".into(), "sent Lunch".into()]));
}

/// The agent hears the no all the same, with the window as it saw it last.
#[test]
fn a_no_counts_also_while_another_agent_has_the_app() {
    let (desk, out, told) = while_held(Said::No);
    assert!(
        out.text.contains("didn't allow it") && out.text.contains("[e2] button \"Send\""),
        "{}",
        out.text
    );
    assert!(out.text.contains("how it was last seen"), "{}", out.text);
    assert_eq!((told, desk.record()), (vec![false], vec!["frobnicated".into()]));
}

/// What they allowed for this call was hours ago. What is for the whole job stays.
#[test]
fn earlier_yeses_end_with_it() {
    let mut desk = desk();
    desk.caller = Caller::default();
    let person = sleeper(&[Said::Once, Said::Rests, Said::Once, Said::Once], |_| Said::Opened);
    let out = does(&desk, &person, &[SEND, COPY]);
    let all = person.whats();
    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!((&all[0], &all[1]), (&all[2], &all[3]), "the app, then the step, twice, and neither is new");
    assert!(!out.failed, "{}", out.text);
    assert_eq!(desk.record(), ["sent Lunch", "copied"]);
}

#[test]
fn being_in_an_app_can_rest_as_well() {
    let mut desk = desk();
    desk.caller = Caller::default();
    let person = sleeper(&[Said::Rests, Said::Once], |_| Said::Opened);
    *person.newest.lock().unwrap() = Some(known(Caller::default()));
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let out = desk.engine.look(&call, Some("Mail"), None, None);
    assert!(!out.failed, "{}", out.text);
    let all = person.whats();
    assert_eq!((all.len(), &all[0]), (2, &all[1]));
    assert_eq!(person.asked.lock().unwrap()[1].always, None);
}

/// A rule that asks before an app comes in front, as opening one can do.
fn asks_for_front(desk: &mut Desk) {
    let rule = Rule { answer: Answer::Ask, ..allows("asks", Some(What::Front), Where::AnyApp) };
    desk.caller.layers[0].rules.push(rule);
}

#[test]
fn starting_an_app_too() {
    for (says, starts) in [(Said::No, false), (Said::Once, true)] {
        let mut desk = desk();
        asks_for_front(&mut desk);
        desk.fake.world().apps[0].app.running = false;
        let person = sleeper(&[Said::Rests, says], |_| {
            assert!(!desk.fake.world().apps[0].app.running);
            Said::Opened
        });
        let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
        let out = desk.engine.look(&call, Some("Mail"), None, None);
        assert_eq!((person.whats().len(), out.failed), (2, !starts), "{}", out.text);
    }
}

/// The yes to the step was given before the question about the front rested, and is none any more.
#[test]
fn a_yes_from_before_another_question_rested_ends_too() {
    let mut desk = desk();
    asks_for_front(&mut desk);
    desk.fake.world().apps[0].nth(4).unwrap().shy = true;
    let person = sleeper(&[Said::Once, Said::Rests, Said::Once, Said::No], |_| Said::Opened);
    let out = does(&desk, &person, &[SEND]);
    let all = person.whats();
    assert!(all.len() == 4 && all[3].0.contains("Send"), "{all:?}");
    assert!(!all[3].0.contains("since your yes"), "{all:?}");
    assert!(out.failed && desk.record().is_empty(), "{}", out.text);
}

#[test]
fn a_stop_while_it_rests_ends_it() {
    let desk = desk();
    let person = sleeper(&[Said::Rests, Said::Once], |_| {
        desk.engine.stop(true);
        desk.engine.stop(false);
        Said::Opened
    });
    let out = does(&desk, &person, &[SEND]);
    assert!(!out.over && out.text.contains("Stopped by the person"), "{}", out.text);
    assert!(person.whats().len() == 1 && desk.record().is_empty());
}

/// What the agent chose in the same call, and nobody was asked about yet, is still told of.
#[test]
fn a_choice_from_before_it_is_not_forgotten() {
    use common::dialog::{CREATE, PHONE, with};
    let desk = with(vec![]);
    let person = sleeper(&[Said::Rests, Said::No], |_| Said::Opened);
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let out = desk.engine.act(&call, "Browser", &[step(PHONE), step(CREATE)].into_iter().collect());
    assert!(out.text.contains("It is only chosen"), "{}", out.text);
    let asked = person.asked.lock().unwrap();
    assert!(asked.len() == 2 && asked[1].what.contains("“Phone” on") && !asked[1].changed, "{asked:?}");
}

/// A list that was open is closed while they are asked, each time, and open again for the step.
#[test]
fn an_option_is_chosen_after_it_rested() {
    use common::dialog::page;
    let desk = page(vec![w(Role::Popup, "Plan").offers(&["Small", "Delete all"])]);
    let person = sleeper(&[Said::Rests, Said::Once], |_| {
        assert!(!desk.fake.world().apps[0].nth(3).unwrap().open);
        Said::Opened
    });
    let call = Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let out =
        desk.engine.act(&call, "Browser", &[step(("choose", "Plan", "Delete all"))].into_iter().collect());
    assert!(
        !out.failed && person.whats() == vec![person.whats()[0].clone(); 2],
        "{:?} {}",
        person.whats(),
        out.text
    );
}

/// To have the app in front was for then.
#[test]
fn a_front_step_ends_with_it() {
    for (says, times) in [(Said::Rests, 1), (Said::Once, 2)] {
        let desk = desk();
        let person = sleeper(&[says, Said::Once], |_| Said::Opened);
        let out = does(&desk, &person, &[("front", "", ""), SEND]);
        assert!(!out.failed && out.borrowed.len() == times, "{:?} {}", out.borrowed, out.text);
    }
}
