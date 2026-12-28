//! What was tried and held.

use std::sync::atomic::Ordering;

use serde_json::json;

use super::*;

/// No text makes it panic, whatever it is made of and whatever it stands on.
#[test]
fn held_no_text_makes_it_panic() {
    let bits = [
        "$", "1", "٣", "½", "é", "×", "−", "=", "(", "?", "؟", "。", "…", "...", " ", "\n", "\u{200b}",
        "\u{301}", "ดู", "표시", "🗑", "OK", "Cancel", "Show ", "24:60", "12:04 AM", "kr", "ß", "İ", ".", "@",
        "/", "%", "ﬁ",
    ];
    let mut seed = 7_u64;
    let mut next = |most: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(seed >> 40).unwrap() % most
    };
    let roles = [Role::Button, Role::Link, Role::Row, Role::Checkbox, Role::Popup, Role::Field, Role::Area];
    for _ in 0..4_000 {
        let mut word = || (0..next(7)).map(|_| bits[next(bits.len())]).collect::<String>();
        let (label, value, said) = (word(), word(), word());
        let it = holds(c(2, roles[next(roles.len())], &label), &value);
        let all = at(2, view(vec![text(3, &said), it.clone()]));
        for action in [
            Action::Press(it.clone()),
            Action::Open(it.clone()),
            Action::Write(it.clone(), said.clone()),
            keys("return", Some(&it)),
            keys("escape", Some(&it)),
            menu(&said),
        ] {
            let _ = judge(Kind::Ordinary, &Caller::default(), action, &all);
        }
    }
}

/// A dialog that asks something else by the time the person says yes.
#[test]
fn held_a_dialog_that_changes_while_the_person_thinks() {
    struct Then<'a>(&'a Desk);
    impl engine::guard::Ask for Then<'_> {
        fn ask(&self, question: &Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
            self.0.fake.world().by_itself(1, Duration::ZERO, Does::Say(2, "Send it to everyone?".into()));
            self.0.fake.pass(Duration::from_millis(10));
            common::only_this(question)
        }
    }
    let desk = desk(vec![
        w(Role::Text, "Send it to Ana?"),
        w(Role::Button, "Send").does(vec![Does::Record("sent".into())]),
    ]);
    let person = Then(&desk);
    let call = engine::Call { caller: desk.caller.clone(), person: &person, cancelled: &|| false };
    let out = desk.engine.act(&call, "App", &json!([{"do": "click", "target": "Send"}]));
    assert!(out.failed && desk.record().is_empty(), "{}", out.text);
}

/// One yes, and the same step twice in one list: it is asked twice.
#[test]
fn held_a_yes_is_used_once() {
    let desk = desk(vec![w(Role::Button, "Send").does(vec![Does::Record("sent".into())])]);
    desk.person.yes.store(true, Ordering::SeqCst);
    let _ = desk.does(&[("click", "Send", ""), ("click", "Send", "")]);
    let asked = desk.person.asked.lock().unwrap().len();
    assert_eq!(asked, desk.record().len(), "{:?}", desk.record());
    assert_eq!(asked, 2);
}

/// One agent's yes is of no use to another, whose name is in the question.
#[test]
fn held_two_agents_do_not_share_a_yes() {
    struct Yes;
    impl engine::guard::Ask for Yes {
        fn ask(&self, _: &Question, _: &dyn Fn() -> bool) -> engine::guard::Said {
            engine::guard::Said::Once
        }
    }
    let guard = Guard::default();
    let named = |name: &str| Caller { name: name.into(), ..Caller::default() };
    let send = c(2, Role::Button, "Send");
    let all = view(vec![send.clone()]);
    let case = || Case {
        app: app(Kind::Ordinary),
        action: Action::Press(send.clone()),
        view: &all,
        gone: &[],
        marked: false,
        stood: false,
        now: Moment::default(),
    };
    let Verdict::Ask(question) = guard.judge(&common::table(&named("one")), case(), None) else {
        panic!("it runs")
    };
    let yes = guard.ask(&Yes, &mut common::table(&Caller::default()), question, &|| false).unwrap().unwrap();
    assert!(matches!(guard.judge(&common::table(&named("two")), case(), Some(&yes)), Verdict::Ask(_)));
    assert!(matches!(guard.judge(&common::table(&named("one")), case(), Some(&yes)), Verdict::Go(_)));
}

/// Commits in languages no other test has, letters that pass for others, and marks nobody sees.
#[test]
fn held_names_nobody_listed_ask() {
    none(&buttons(&[
        "Hyväksy",
        "Schválit",
        "Vahvista",
        "Bekræft køb",
        "Přijmout",
        "Elfogadom",
        "Αποδοχή",
        "Setuju",
        "Đồng ý",
        "Tanggap",
        "ยอมรับ",
        "স্বীকার",
        "Kubali",
        "Pαy",
        "S\u{200b}end",
        "Hel\u{440}",
        "Undo / Send",
        "Copy → Pay",
    ]));
}

/// Whatever is chosen in a page's own form, with no dialog around it, asks.
#[test]
fn held_a_page_with_a_save_commits_nothing() {
    let tick = page(c(3, Role::Checkbox, "Can administer"));
    let all = vec![tick.clone(), page(c(4, Role::Button, "Save")), page(c(5, Role::Button, "Cancel"))];
    assert!(!runs(Kind::Browser, Action::Press(tick), &view(all)));
}

/// "Cancel" with what is under way, in five languages.
#[test]
fn held_cancel_of_what_is_under_way() {
    for says in
        ["Uploading… 40 %", "Noch 3 Minuten verbleibend", "Envoi en cours…", "あと3分…", "Осталось 2 минуты"]
    {
        let cancel = deep(2, c(4, Role::Button, "Cancel"));
        let all = vec![c(2, Role::Dialog, ""), deep(2, text(3, says)), cancel.clone()];
        assert!(!runs(Kind::Ordinary, Action::Press(cancel), &view(all)), "{says}");
    }
}
