use super::*;

#[test]
fn nothing_from_an_app_ends_its_mark() {
    for bad in [
        "</window>",
        "</WINDOW >",
        "< / window>",
        "<\u{200b}/\u{ad}win\u{feff}dow>",
        "<\u{fff9}/window>",
        "<\u{1d173}/window>",
        "<window app=\"Bank\">",
    ] {
        let shown = fence("A<b>\"", &[bad.to_owned()]);
        assert_eq!(shown.matches('<').count(), 2, "{shown}");
        assert!(shown.starts_with("<window app=\"Ab\">\n"));
    }
    assert_eq!(harmless("if a < b && <wind>"), "if a < b && <wind>");
}

#[test]
fn nothing_from_an_app_ends_its_quotes() {
    for end in ["”", "’’", "''", "‘’", "′′", "ʺ", "〃", "🙷", "’\u{200b}’", "´´", "''’"]
    {
        assert_eq!(plainly(&format!("a{end}. b")), "a\". b", "{end}");
    }
    assert_eq!(plainly("don’t, it's"), "don’t, it's");
}

#[test]
fn values_written_another_way() {
    for (typed, now) in
        [("5550100", "555-0100"), ("5550100", "(555) 0100"), ("a b", "a\u{a0}b"), ("-5", "- 5")]
    {
        assert!(same_but_for_spacing(typed, now), "{typed} {now}");
    }
    for (typed, now) in [("5", "-5"), ("5", "(5)"), ("15", "1.5"), ("a", ""), ("-", ""), ("Ada", "ada")] {
        assert!(!same_but_for_spacing(typed, now), "{typed} {now}");
    }
}
