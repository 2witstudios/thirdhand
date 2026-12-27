use super::*;

#[test]
fn looking_and_showing() {
    for name in
        [" view the order ", " show ", " show grid ", " nach oben anzeigen ", " 자세히 보기 ", " 显示更多 "]
    {
        assert!(shows(name), "{name}");
    }
    for name in [
        " show interest ",
        " show me as online ",
        " view and pay ",
        " schaden anzeigen ",
        " 체험해보기 ",
        " 스팸으로 표시 ",
        " preview then send ",
        " showing ",
        " viewpoint ",
        " findings ",
    ] {
        assert!(!shows(name), "{name}");
    }
}
