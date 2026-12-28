use super::*;

const MS: u64 = 1000;
const LIMITS: Limits = Limits { front: 0, keyboard: 300, opening: 0 };

/// A person who types "ab", clicks, copies, pastes, and goes to their other window, with everything arriving 5 ms later.
fn day() -> Story {
    let did = |at: u64, desk, what: &str| Did { at: at * MS, desk, what: what.into() };
    let mut s = Story {
        began: MS,
        ended: 9000 * MS,
        did: vec![did(100, 0, "key a"), did(200, 0, "key b"), did(1000, 0, "down 5,5"), did(1050, 0, "up 5,5"), did(2000, 0, "copy left 1"), did(3000, 0, "paste left 1"), did(4000, 1, "down 9,9"), did(4040, 1, "up 9,9"), did(5000, 1, "key c")],
        moving: vec![(900 * MS, 1000 * MS), (3900 * MS, 4000 * MS)],
        switched: vec![(0, 0), (4000 * MS, 1)],
        steps: vec![(0, "click Save".into()), (4500 * MS, "choose Plan".into())],
        seen: vec![(MS, Seen::Front(Ok(0))), (950 * MS, Seen::Pointer(5, 5)), (2003 * MS, Seen::Clipboard), (3950 * MS, Seen::Pointer(9, 9)), (4010 * MS, Seen::Front(Ok(1)))],
        ..Story::default()
    };
    s.got = s.did.iter().map(|d| Got { at: d.at + 5 * MS, desk: d.desk, what: d.what.clone() }).collect();
    s.got.push(Got { at: 4012 * MS, desk: 0, what: "focus lost".into() });
    s.got.push(Got { at: 4014 * MS, desk: 1, what: "focus".into() });
    s
}

fn lost(s: &Story) -> Vec<(String, String)> {
    let r = judge(s, LIMITS);
    let all: Vec<_> = r["lost"].as_array().unwrap().iter().map(|l| (l["what"].as_str().unwrap().into(), l["during"].as_str().unwrap().into())).collect();
    assert_eq!(r["ok"], all.is_empty());
    all
}

fn one(s: &Story, what: &str, during: &str) {
    let l = lost(s);
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].0.contains(what) && l[0].1 == during, "{l:?}");
}

#[test]
fn an_undisturbed_person_lost_nothing() {
    let r = judge(&day(), LIMITS);
    assert_eq!(r["lost"], json!([]));
    assert_eq!(r["borrowed"], json!([]));
    assert_eq!(r["typed"], json!({ "click Save": 2, "choose Plan": 1 }));
    assert_eq!((&r["did"]["keys"], &r["did"]["switches"], &r["slowest_ms"]), (&json!(3), &json!(2), &json!(5)));
}

#[test]
fn each_kind_of_input_is_missed_and_named_with_its_step() {
    for (what, during) in [("key b", "click Save"), ("up 5,5", "click Save"), ("copy left 1", "click Save"), ("paste left 1", "click Save"), ("key c", "choose Plan")] {
        let mut s = day();
        s.got.retain(|g| g.what != what);
        one(&s, &format!("“{what}” never arrived"), during);
    }
}

#[test]
fn text_from_elsewhere_and_swapped_keys_are_noticed() {
    let mut s = day();
    s.got.insert(2, Got { at: 300 * MS, desk: 0, what: "key z".into() });
    one(&s, "key z”, which they didn't do", "click Save");
    let mut s = day();
    s.got.swap(0, 1);
    assert_eq!(lost(&s).len(), 2);
}

#[test]
fn a_paste_of_something_else_is_noticed() {
    let mut s = day();
    s.got[5].what = "paste agent's text".into();
    assert!(lost(&s).iter().any(|l| l.0.contains("agent's text")));
}

#[test]
fn borrowing_is_logged_and_held_to_its_limit() {
    let mut s = day();
    s.seen.extend([(5100 * MS, Seen::Menu(Some("Form".into()))), (5300 * MS, Seen::Menu(None))]);
    let r = judge(&s, LIMITS);
    assert_eq!(r["lost"], json!([]));
    assert_eq!(r["borrowed"], json!([{ "what": "menu", "by": "Form", "at_ms": 5099, "ms": 200, "during": "choose Plan" }]));
    s.seen.pop();
    one(&s, "Form had a menu open for 3900 ms", "choose Plan");
    let mut s = day();
    s.seen.extend([(6000 * MS, Seen::Front(Err("Form".into()))), (6020 * MS, Seen::Front(Ok(1)))]);
    one(&s, "Form had the front for 20 ms", "choose Plan");
}

#[test]
fn a_window_over_theirs_is_a_loss() {
    let mut s = day();
    s.seen.extend([(5100 * MS, Seen::Cover(Some("Form".into()))), (5400 * MS, Seen::Cover(None))]);
    one(&s, "Form had a window over theirs for 300 ms; 0 is allowed", "choose Plan");
}

#[test]
fn an_opening_of_a_list_is_counted_apart() {
    let judged = |change: &dyn Fn(&mut Story)| {
        let mut s = day();
        s.seen.extend([(4980 * MS, Seen::Menu(Some("Form".into()))), (4985 * MS, Seen::Cover(Some("Form".into()))), (5010 * MS, Seen::Menu(None)), (5080 * MS, Seen::Cover(Some("Mail".into()))), (5100 * MS, Seen::Cover(None))]);
        change(&mut s);
        judge(&s, Limits { opening: 1, ..LIMITS })
    };
    let r = judged(&|s| s.got.retain(|g| g.what != "key c"));
    assert_eq!((&r["ok"], &r["openings"]), (&json!(true), &json!([{ "by": "Form", "at_ms": 4979, "ms": 30, "keys": 1, "pressed": 1, "copies": 0, "seen": true, "during": "choose Plan" }])));
    // It is no loss, and named all the same.
    assert_eq!((&r["lost"], &r["never_arrived"]), (&json!([]), &json!([{ "at_ms": 4999, "what": "key c", "during": "choose Plan" }])));
    // One key more than it may take, a key at another time, a click, a window that stays, and a list that does.
    let bad: [&dyn Fn(&mut Story); 5] = [
        &|s| s.did.extend(["key d", "key e"].map(|k| Did { at: 5001 * MS, desk: 1, what: k.into() })),
        &|s| s.got.retain(|g| g.what != "key b"),
        &|s| s.did.push(Did { at: 5001 * MS, desk: 1, what: "down 1,1".into() }),
        &|s| s.seen.retain(|(_, w)| *w != Seen::Cover(None)),
        &|s| s.seen.retain(|(_, w)| *w != Seen::Menu(None)),
    ];
    for (i, change) in bad.iter().enumerate() {
        assert_eq!(judged(*change)["ok"], json!(false), "{i}");
    }
}

#[test]
fn a_key_pressed_in_an_opening_counts_though_it_arrived() {
    // Key c is pressed at 5000 ms, and arrives.
    let judged = |list: (u64, u64), front: Option<(u64, u64)>| {
        let mut s = day();
        s.seen.extend([(list.0 * MS, Seen::Menu(Some("Form".into()))), (list.1 * MS, Seen::Menu(None))]);
        s.seen.extend(front.into_iter().flat_map(|(from, to)| [(from * MS, Seen::Front(Err("Form".into()))), (to * MS, Seen::Front(Ok(1)))]));
        s.seen.sort_by_key(|(at, _)| *at);
        judge(&s, Limits { opening: 1, ..LIMITS })["openings"][0].clone()
    };
    // During the list, just before it, and before it while its app had the front already.
    for (list, front, pressed) in [((4980, 5010), None, 1), ((5010, 5040), None, 0), ((5010, 5040), Some((4990, 5050)), 1)] {
        let o = judged(list, front);
        assert_eq!((&o["keys"], &o["pressed"]), (&json!(0), &json!(pressed)), "{o}");
    }
}

#[test]
fn a_loss_comes_with_the_whole_record() {
    let mut s = day();
    assert_eq!(judge(&s, LIMITS)["record"], json!(null));
    s.got.retain(|g| g.what != "key c");
    let record = judge(&s, LIMITS)["record"].to_string();
    assert!(record.contains("did, window 1: key c") && !record.contains("got, window 1: key c"), "{record}");
}

#[test]
fn a_list_that_came_and_went_unseen_is_an_opening() {
    let judged = |gap: Option<u64>, opening| {
        let mut s = day();
        s.seen.extend([(5200 * MS, Seen::Cover(Some("Form".into()))), (5300 * MS, Seen::Cover(None))]);
        s.blind.extend(gap.map(|ms| ((5200 - ms) * MS, 5200 * MS)));
        judge(&s, Limits { opening, ..LIMITS })
    };
    let r = judged(Some(90), 1);
    assert_eq!((&r["ok"], &r["openings"]), (&json!(true), &json!([{ "by": "Form", "at_ms": 5109, "ms": 90, "keys": 0, "pressed": 0, "copies": 0, "seen": false, "during": "choose Plan" }])));
    // The watcher looked all the while, the gap is longer than a list may be open, or no list may open at all.
    for (gap, opening) in [(None, 1), (Some(LIMITS.keyboard + 50), 1), (Some(90), 0)] {
        assert_eq!(judged(gap, opening)["ok"], json!(false), "{gap:?}, {opening}");
    }
}

#[test]
fn a_window_that_came_with_the_front_is_no_list() {
    // As in run 52196499075, the AppKit form: the front came and went, and no list was seen. Key c was lost to the front.
    let judged = |front: &str| {
        let mut s = day();
        s.got.retain(|g| g.what != "key c");
        s.seen.extend([(4960 * MS, Seen::Front(Err(front.into()))), (5020 * MS, Seen::Cover(Some("Form".into()))), (5085 * MS, Seen::Front(Ok(1))), (5218 * MS, Seen::Cover(None))]);
        s.blind.push((4981 * MS, 5020 * MS));
        judge(&s, Limits { opening: 1, ..LIMITS })
    };
    let r = judged("Form");
    assert_eq!((&r["openings"], r["lost"].as_array().unwrap().len()), (&json!([]), 3), "{r}");
    // Somebody else's front says nothing of this window.
    assert_eq!(judged("Mail")["openings"][0]["keys"], json!(1));
}

#[test]
fn a_window_that_lost_the_keyboard_counts_once() {
    let mut s = day();
    s.got.extend([Got { at: 6000 * MS, desk: 1, what: "focus lost".into() }, Got { at: 6400 * MS, desk: 1, what: "focus".into() }]);
    one(&s, "something had the keyboard for 400 ms", "choose Plan");
    s.seen.extend([(6001 * MS, Seen::Front(Err("Form".into()))), (6399 * MS, Seen::Front(Ok(1)))]);
    one(&s, "Form had the front for 398 ms", "choose Plan");
}

#[test]
fn a_key_on_its_way_as_a_list_opens_is_that_openings() {
    let after = |ms: u64| {
        let mut s = day();
        s.got.retain(|g| g.what != "key c");
        s.seen.extend([((5000 + ms) * MS, Seen::Menu(Some("Form".into()))), ((5030 + ms) * MS, Seen::Menu(None))]);
        judge(&s, Limits { opening: 1, ..LIMITS })["ok"].clone()
    };
    assert_eq!((after(111), after(140)), (json!(true), json!(false)));
}

#[test]
fn the_wrong_window_of_theirs_in_front_is_noticed() {
    let mut s = day();
    s.seen.push((6000 * MS, Seen::Front(Ok(0))));
    one(&s, "other window", "choose Plan");
}

#[test]
fn a_moved_pointer_and_a_written_clipboard_are_noticed() {
    let mut s = day();
    s.seen.push((6000 * MS, Seen::Pointer(1, 1)));
    one(&s, "the pointer went to 1,1", "choose Plan");
    let mut s = day();
    s.seen.push((2500 * MS, Seen::Clipboard));
    one(&s, "clipboard was written", "click Save");
}

#[test]
fn slow_arrival_is_a_loss_past_the_limit() {
    let mut s = day();
    s.got[8].at += 400 * MS;
    assert!(lost(&s)[0].0.contains("took 405 ms to arrive"));
}

#[test]
fn nobody_in_front_is_fine_only_while_they_change_windows() {
    let mut s = day();
    s.seen.insert(4, (4002 * MS, Seen::Front(Err(NOBODY.into()))));
    assert_eq!(lost(&s), []);
    s.seen.extend([(6000 * MS, Seen::Front(Err(NOBODY.into()))), (6005 * MS, Seen::Front(Ok(1)))]);
    one(&s, "nobody had the front for 5 ms", "choose Plan");
}

#[test]
fn what_a_held_up_watcher_sees_late_is_still_theirs() {
    let mut s = day();
    s.seen.push((1200 * MS, Seen::Pointer(5, 5)));
    one(&s, "the pointer went to 5,5", "click Save");
    s.blind.push((990 * MS, 1200 * MS));
    assert_eq!(lost(&s), []);
    s.blind.push((6000 * MS, 6600 * MS));
    one(&s, "nobody looked for 600 ms", "choose Plan");
}

#[test]
fn their_windows_in_another_order_are_noticed() {
    let mut s = day();
    // As they left them, before and after they changed windows, which itself may take a moment.
    s.seen.extend([(2 * MS, Seen::Order(vec![0, 1, 2])), (4100 * MS, Seen::Order(vec![1, 0, 2]))]);
    assert_eq!(lost(&s), []);
    // The notes come up from beneath the other app's window, and go back.
    let mut up = s.clone();
    up.seen.extend([(2500 * MS, Seen::Order(vec![0, 2, 1])), (2700 * MS, Seen::Order(vec![0, 1, 2]))]);
    up.seen.sort_by_key(|s| s.0);
    one(&up, "had their windows in another order for 200 ms", "click Save");
    // They never go back: one loss, however the person moves on.
    up.seen = s.seen.clone();
    up.seen.push((5000 * MS, Seen::Order(vec![1, 2, 0])));
    one(&up, "for 4000 ms", "choose Plan");
    // A window that is gone, too.
    up.seen.pop();
    up.seen.push((5000 * MS, Seen::Order(vec![1, 0])));
    one(&up, "in another order", "choose Plan");
    // Around the opening of a list it is that opening's, until the windows have to be back.
    let around = |back: u64| {
        let mut s = s.clone();
        s.seen.extend([(5000 * MS, Seen::Menu(Some("Form".into()))), (5010 * MS, Seen::Order(vec![2, 1, 0])), (5040 * MS, Seen::Menu(None)), (back * MS, Seen::Order(vec![1, 0, 2]))]);
        judge(&s, Limits { opening: 2, ..LIMITS })["ok"] == true
    };
    assert!(around(5500) && !around(5700));
}

#[test]
fn an_opening_begins_when_their_window_loses_the_keyboard() {
    // The list is seen 160 ms after that, and shut 50 ms later. Key c is lost in between, or none is.
    let judged = |list: bool, back: u64| {
        let mut s = day();
        s.got.retain(|g| g.what != "key c" || !list);
        s.got.push(Got { at: 4990 * MS, desk: 1, what: "focus lost".into() });
        s.got.push(Got { at: back * MS, desk: 1, what: "focus".into() });
        if list {
            s.seen.extend([(5150 * MS, Seen::Menu(Some("Form".into()))), (5200 * MS, Seen::Menu(None))]);
        }
        judge(&s, Limits { opening: 1, ..LIMITS })
    };
    let r = judged(true, 5190);
    assert_eq!((&r["ok"], &r["openings"]), (&json!(true), &json!([{ "by": "Form", "at_ms": 4989, "ms": 210, "keys": 1, "pressed": 1, "copies": 0, "seen": true, "during": "choose Plan" }])));
    // Not back in time after the list, or no list at all: a fault of its own.
    assert!(judged(true, 5900)["lost"][0]["what"].as_str().unwrap().contains("something had the keyboard for 700 ms"));
    assert!(judged(false, 5000)["lost"][0]["what"].as_str().unwrap().contains("something had the keyboard for 10 ms"));
}

#[test]
fn a_second_list_that_nobody_saw_is_not_the_first_ones_doing() {
    // As it went on macOS 15 (run 52110144413, seed 11): after one list, another came and went between two looks. Then a third
    // app's window passed over theirs, as theirs were put back.
    let judged = |again: bool| {
        let mut s = day();
        s.seen.extend([(5200 * MS, Seen::Menu(Some("Form".into()))), (5250 * MS, Seen::Menu(None))]);
        s.seen.extend([(5612 * MS, Seen::Cover(Some("Form".into()))), (5679 * MS, Seen::Cover(Some("Mail".into()))), (5714 * MS, Seen::Cover(None))]);
        s.blind.extend([(5587 * MS, 5612 * MS), (5655 * MS, 5679 * MS)]);
        if again {
            s.got.extend([Got { at: 5576 * MS, desk: 1, what: "focus lost".into() }, Got { at: 5604 * MS, desk: 1, what: "focus".into() }]);
        }
        judge(&s, Limits { opening: 1, ..LIMITS })
    };
    let r = judged(true);
    assert_eq!(r["lost"], json!([]));
    let all: Vec<_> = r["openings"].as_array().unwrap().iter().map(|o| (&o["at_ms"], &o["ms"], &o["seen"])).collect();
    assert_eq!(all, [(&json!(5199), &json!(50), &json!(true)), (&json!(5575), &json!(36), &json!(false))]);
    assert_eq!(judged(false)["openings"].as_array().unwrap().len(), 1);
}

#[test]
fn a_paste_of_the_older_text_follows_from_a_copy_that_an_opening_took() {
    let judged = |earlier: Option<&str>, pasted: &str, opened_at: u64| {
        let mut s = day();
        s.got.retain(|g| g.what != "copy left 1");
        s.seen.retain(|(_, w)| *w != Seen::Clipboard);
        s.got.iter_mut().filter(|g| g.what == "paste left 1").for_each(|g| g.what = format!("paste {pasted}"));
        if let Some(text) = earlier {
            s.did.insert(2, Did { at: 500 * MS, desk: 0, what: format!("copy {text}") });
            s.got.insert(2, Got { at: 505 * MS, desk: 0, what: format!("copy {text}") });
        }
        s.seen.extend([(opened_at * MS, Seen::Menu(Some("Form".into()))), ((opened_at + 30) * MS, Seen::Menu(None))]);
        judge(&s, Limits { opening: 1, ..LIMITS })
    };
    for earlier in [None, Some("right 1")] {
        let r = judged(earlier, "right 1", 1990);
        assert_eq!((&r["ok"], &r["openings"][0]["keys"], &r["openings"][0]["copies"]), (&json!(true), &json!(1), &json!(1)), "{r}");
        // The paste did arrive, so the copy is all that didn't.
        assert_eq!(r["never_arrived"].as_array().unwrap().iter().map(|n| &n["what"]).collect::<Vec<_>>(), ["copy left 1"]);
    }
    // Text that isn't what they had copied before, and a copy that no opening took.
    assert_eq!(judged(Some("right 1"), "agent's text", 1990)["ok"], json!(false));
    assert_eq!(judged(Some("right 1"), "right 1", 2500)["ok"], json!(false));
}
