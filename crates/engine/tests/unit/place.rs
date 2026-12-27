use super::Site;

#[test]
fn where_what_is_typed_leads() {
    for (text, to) in [
        ("https://github.com/a", Some("github.com")),
        ("github.com/a?b=c", Some("github.com")),
        ("bank.example.com@evil.example.com", Some("evil.example.com")),
        ("github.com:8080", None),
        ("github", None),
        ("GitHub.com", Some("github.com")),
        ("192.0.2.1/a", Some("192.0.2.1")),
        ("https://127.1/", None),
        ("0177.0.0.1", None),
        ("what is github.com", None),
        ("https://bank.example.com\\@evil.example.com", None),
        ("file:///docs/a.html", None),
        ("javascript:alert(1)", None),
        ("view-source:https://github.com/", None),
        ("github.com./a", None),
        ("https://github.com.:443/", None),
        ("", None),
    ] {
        assert_eq!(Site::typed(text), to.map(|host| Site::Host(host.to_owned())), "{text}");
    }
}
