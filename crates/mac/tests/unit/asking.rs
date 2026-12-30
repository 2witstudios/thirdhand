use objc2_application_services::AXError;

use super::*;

/// What a field of this name says, with this for its sort and "words" in it.
fn field(sort: Value, name: &str) -> Vec<Value> {
    let mut all = vec![Value::of(Some("AXTextField")), sort];
    all.extend((2..FACTS.len()).map(|n| Value::of((FACTS[n] == "AXValue").then_some("words"))));
    all.push(Value::of(Some(name)));
    all
}

#[test]
fn a_field_that_leaves_out_its_sort_counts_only_by_a_plain_fields_name() {
    let mut sorts = Sorts::default();
    let silent = |name| field(Value::of(None), name);
    assert!(sorts.sure(&silent("text field")).is_none(), "nothing is known yet");
    // It couldn't say, so nothing is learnt from it.
    sorts.learn(&field(Value::why(AXError::CannotComplete), "odd"));
    assert!(sorts.sure(&silent("odd")).is_none());
    sorts.learn(&field(Value::why(AXError::AttributeUnsupported), "text field"));
    assert_eq!(sorts.sure(&silent("text field")).map(|f| f.value), Some("words".into()));
    sorts.learn(&field(Value::of(Some(SECRET)), "secure text field"));
    assert!(sorts.sure(&silent("secure text field")).is_none());
    assert!(sorts.sure(&silent("")).is_none());
    // One for a password goes by the same name: no longer to be trusted, whatever comes after.
    sorts.learn(&field(Value::of(Some(SECRET)), "text field"));
    sorts.learn(&field(Value::why(AXError::AttributeUnsupported), "text field"));
    assert!(sorts.sure(&silent("text field")).is_none());
    // One that says its sort is known by that.
    assert!(sorts.sure(&field(Value::of(Some(SECRET)), "text field")).is_some());
}

/// What something says for each of [`FACTS`], where this names one of them. All else it has not.
fn said(role: &str, of: &str, says: fn() -> Value) -> Vec<Value> {
    let none = || Value::why(AXError::NoValue);
    let mut all: Vec<_> = FACTS.iter().map(|name| if *name == of { says() } else { none() }).collect();
    all[0] = Value::of(Some(role));
    all
}

#[test]
fn what_was_left_out_without_a_word_is_asked_again_and_what_could_not_be_told_is_known() {
    let sure = |all: &[Value]| Sorts::default().sure(all);
    for (role, of) in [("AXStaticText", "AXValue"), ("AXLink", "AXURL"), ("AXWebArea", "AXURL")] {
        assert!(sure(&said(role, of, || Value::of(None))).is_none(), "{role}");
        assert!(sure(&said(role, of, || Value::why(AXError::NoValue))).is_some(), "{role} has none");
        let refused = sure(&said(role, of, || Value::why(AXError::Failure))).unwrap().unread;
        assert_eq!((refused.value, refused.address), (of == "AXValue", of == "AXURL"));
    }
    assert!(sure(&said("AXButton", "AXURL", || Value::of(None))).is_some(), "a button has none");
    // A description doesn't stand for a title that it couldn't tell.
    let mut all = said("AXButton", "AXTitle", || Value::why(AXError::Failure));
    all[3] = Value::of(Some("blue"));
    assert!(sure(&all).unwrap().unread.name);
    all[2] = Value::of(Some("Buy"));
    assert!(!sure(&all).unwrap().unread.name);
    // The text that names it counts if only what describes it couldn't be told, and not if its title couldn't.
    let switch = |of| said("AXCheckBox", of, || Value::why(AXError::Failure));
    assert!(untitled(&switch("AXDescription")) && !untitled(&switch("AXTitle")));
    assert!(untitled(&said("AXCheckBox", "AXTitle", || Value::of(Some("")))), "an empty one is none");
    assert!(sure(&switch("AXDescription")).unwrap().unread.name, "it is unread without that text");
}

/// Asks about something of an app that isn't there, so every question of its own fails.
fn whole(all: &[Value]) -> Result<Facts<El>, Lost> {
    let (questions, rows, sorts) = (Questions::new(), Names::new(&[]), RefCell::default());
    let (ahead, early, texts, met) = Default::default();
    let until = clock::now() + std::time::Duration::from_secs(1);
    let asking =
        Asking { questions: &questions, rows: &rows, sorts: &sorts, until, ahead, early, texts, met };
    asking.whole(&El::app(99_999_999), all, facts(all).unwrap())
}

#[test]
fn nothing_more_is_asked_while_the_app_has_the_front_for_us() {
    let (questions, rows, sorts) = (Questions::new(), Names::new(&[]), RefCell::default());
    let ask = |met| {
        let (ahead, early, texts) = Default::default();
        // There is no time left, so whatever is asked goes wrong.
        let until = clock::now();
        let asking =
            Asking { questions: &questions, rows: &rows, sorts: &sorts, until, ahead, early, texts, met };
        asking.met(&El::app(99_999_999))
    };
    assert_eq!(ask(None), Ok(()));
    assert_eq!(ask(Some(RefCell::default())), Err(Lost::Late), "it was asked");
}

/// Something without a title that has this to help with it, and says this of its label. With what a field shows when it is
/// empty, if it is asked by itself.
fn helped(role: &str, label: Value, hint: Option<&str>) -> Vec<Value> {
    let mut all = said(role, "AXHelp", || Value::of(Some("choose how you pay")));
    all[LABEL] = label;
    if let Some(hint) = hint {
        all.extend([Value::of(None), Value::of(Some(hint))]);
    }
    all
}

#[test]
fn a_label_that_could_not_be_told_has_nothing_in_its_place() {
    for role in ["AXPopUpButton", "AXTextField"] {
        // By itself and in a whole window.
        for hint in [Some("you@example.com"), None] {
            let about = whole(&helped(role, Value::why(AXError::Failure), hint)).unwrap();
            assert!(about.unread.name, "{role}, {hint:?}");
        }
    }
    // That it has none is an answer.
    let none = || Value::why(AXError::NoValue);
    let popup = whole(&helped("AXPopUpButton", none(), Some(""))).unwrap();
    assert_eq!((popup.label.as_str(), popup.unread.name), ("choose how you pay", false));
    assert_eq!(
        whole(&helped("AXTextField", none(), Some("you@example.com"))).unwrap().label,
        "you@example.com"
    );
}

#[test]
fn a_label_that_does_not_answer_is_not_told_and_what_is_no_text_here_is_none() {
    let role = |role: &str| Ok(role.to_owned());
    let says = || Ok(Value::of(Some("Plan")));
    let never = || panic!("it isn't asked for what it holds");
    for lost in [Lost::Unclear, Lost::Gone, Lost::Nothing] {
        assert_eq!(words(|| Err(lost), || Ok(true), never), Ok(None), "{lost:?}");
        assert_eq!(words(|| role(TEXT), || Err(lost), never), Ok(None), "{lost:?}");
    }
    for lost in [Lost::Unclear, Lost::Gone] {
        assert_eq!(words(|| role(TEXT), || Ok(true), || Err(lost)), Ok(None), "{lost:?}");
    }
    assert_eq!(words(|| role(TEXT), || Ok(true), || Err(Lost::Late)), Err(Lost::Late));
    let nothing = Ok(Some(String::new()));
    assert_eq!(words(|| role("AXTextField"), || Ok(true), never), nothing);
    assert_eq!(words(|| role(TEXT), || Ok(false), never), nothing);
    assert_eq!(words(|| role(TEXT), || Ok(true), || Err(Lost::Nothing)), nothing);
    assert_eq!(words(|| role(TEXT), || Ok(true), says), Ok(Some("Plan".to_owned())));
}

#[test]
fn two_things_that_tell_no_window_are_together_by_what_they_are_in() {
    let never = |_| panic!("it isn't asked for what they are in");
    assert_eq!(together([Ok(1), Ok(1)], never), Ok(true));
    assert_eq!(together([Ok(1), Ok(2)], never), Ok(false));
    for lost in [Lost::Unclear, Lost::Nothing] {
        assert_eq!(together([Err(lost), Err(lost)], |_| Ok(7)), Ok(true));
        assert_eq!(together([Err(lost), Err(lost)], Ok), Ok(false));
        // What isn't known of one is never taken for an answer.
        let one = |n| if n == 0 { Ok(7) } else { Err(Lost::Gone) };
        assert_eq!(together([Err(lost), Err(lost)], one), Err(Lost::Gone));
        assert_eq!(together([Ok(1), Err(lost)], never), Err(lost));
        assert_eq!(together([Err(lost), Ok(1)], never), Err(lost));
    }
    assert_eq!(together([Err(Lost::Late), Err(Lost::Late)], never), Err(Lost::Late));
}

/// As the field and its label stand in the window for saving: right in the sheet on macOS 15, and in a split group on 26.
#[test]
fn the_sheet_around_something_is_found_through_what_is_between() {
    // Each stands in the one after it.
    let around = |all: &'static [&'static str]| {
        let up = move |n: &usize| Some(n + 1).filter(|n| *n < all.len()).ok_or(Lost::Nothing);
        sheet(&0, up, move |n: &usize| Ok(all[*n].to_owned()))
    };
    assert_eq!(around(&["AXTextField", "AXSheet", "AXWindow"]), Ok(1));
    assert_eq!(around(&["AXTextField", "AXSplitGroup", "AXSheet", "AXWindow"]), Ok(2));
    assert_eq!(around(&["AXTextField", "AXSplitGroup", "AXWindow"]), Ok(2));
    assert_eq!(around(&["AXTextField", "AXSplitGroup"]), Err(Lost::Nothing), "nothing around it says so");
    assert_eq!(around(&["AXTextField", "", "AXSheet"]), Err(Lost::Unclear), "that could be another sheet");
    assert_eq!(around(&["AXGroup"; 40]), Err(Lost::Unclear));
}

#[test]
fn a_text_that_left_out_its_words_is_not_kept_as_an_empty_one() {
    assert_eq!(text(&said(TEXT, "AXValue", || Value::of(Some("Plan")))), Some("Plan".to_owned()));
    assert_eq!(text(&said(TEXT, "AXValue", || Value::of(None))), None);
    assert_eq!(text(&said(TEXT, "AXValue", || Value::why(AXError::Failure))), None);
    assert_eq!(text(&said("AXTextField", "AXValue", || Value::of(Some("hunter2")))), None);
}

#[test]
fn a_label_left_out_without_a_word_is_asked_for_again_where_something_else_would_be_the_name() {
    let left_out = || Value::of(None);
    for role in ["AXPopUpButton", "AXTextField"] {
        assert!(whole(&helped(role, left_out(), None)).is_err(), "{role}");
    }
    assert!(whole(&said("AXTextField", "AXTitleUIElement", left_out)).is_err());
    // There can be hundreds that nothing names, and nothing false would be said of them.
    let bare = whole(&said("AXPopUpButton", "AXTitleUIElement", left_out)).unwrap();
    assert!(bare.label.is_empty() && !bare.unread.name);
}

/// Apple's picture beside a file's name says so of its description, every time (run 52330135417).
#[test]
fn a_picture_is_silent_only_if_nothing_but_its_description_failed() {
    let picture = |failed: &str, how: Option<AXError>| {
        let mut all = said("AXImage", "AXDescription", || Value::why(AXError::Failure));
        let at = FACTS.iter().position(|name| *name == failed).unwrap();
        all[at] = how.map_or(Value::of(None), Value::why);
        facts(&all).unwrap().unread
    };
    let (failure, late) = (Some(AXError::Failure), Some(AXError::CannotComplete));
    let silent = picture("AXDescription", failure);
    assert!(silent.name && silent.fails);
    assert!(!picture("AXDescription", late).fails && !picture("AXDescription", None).fails);
    for other in FACTS.iter().filter(|name| **name != "AXDescription") {
        assert!(picture(other, Some(AXError::AttributeUnsupported)).fails, "{other}: it has none");
        for how in [failure, late, Some(AXError::InvalidUIElement), None] {
            assert!(!picture(other, how).fails, "{other} {how:?}");
        }
    }
    // One that left something out is asked by itself.
    let mut all = said("AXImage", "AXDescription", || Value::why(AXError::Failure));
    assert!(Sorts::default().sure(&all).is_some());
    all[2] = Value::of(None);
    assert!(Sorts::default().sure(&all).is_none());
}
