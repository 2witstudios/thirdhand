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

/// A link to an app, and those that a browser keeps to itself. Its own pages are known by their links to one another.
#[test]
fn an_address_for_an_app_is_told_from_the_browsers_own() {
    let page = "https://example.com/";
    for to in
        ["mailto:ana@example.com", "tel:1", "zoommtg://x", "web+app.x-1:y", "own://settings/", "ftp://x/"]
    {
        assert_eq!(Site::linked(to, page), Some(Site::App), "{to}");
    }
    let kept = [
        "about:blank",
        "JavaScript:x()",
        "data:,x",
        "file:///a",
        "x-extension://a",
        "C:\\a",
        "1a:b",
        "a b:c",
        ":x",
        "x",
    ];
    for to in kept {
        assert_eq!(Site::linked(to, page), None, "{to}");
    }
    assert_eq!(Site::linked("own://settings/a", "own://settings/"), None);
    // As the address of a page it still tells nothing.
    assert_eq!(Site::of("mailto:ana@example.com"), Site::Untold);
}
