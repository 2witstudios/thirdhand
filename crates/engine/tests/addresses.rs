//! Whose a page is, by its address.

use hands::{Place, Site};

fn host(name: &str) -> Site {
    Site::Host(name.to_owned())
}

#[test]
fn whose_an_address_is() {
    for (address, site) in [
        ("https://github.com/a/b?c#d", "github.com"),
        ("http://github.com", "github.com:80"),
        ("https://github.com:443/", "github.com"),
        ("http://github.com:443/", "github.com:443"),
        ("http://localhost:8080/", "localhost:8080"),
        ("https://ana:secret@example.com/", "example.com"),
        ("https://bank.example.com:x@evil.example.com/", "evil.example.com"),
        ("https://bank.example.com@evil.example.com:8443/@github.com", "evil.example.com:8443"),
        ("https://evil.example.com/https://bank.example.com", "evil.example.com"),
        ("https://evil.example.com?@bank.example.com", "evil.example.com"),
        ("https://evil.example.com#@bank.example.com", "evil.example.com"),
        // "gіthub.com" with a letter that isn't an i.
        ("https://xn--gthub-n4a.com/", "xn--gthub-n4a.com"),
        ("https://ana.github.io/", "ana.github.io"),
        ("https://[::1]:3000/", "[::1]:3000"),
        ("https://[2001:db8::1]/", "[2001:db8::1]"),
        ("http://192.0.2.1/", "192.0.2.1:80"),
        ("blob:https://example.com/5e1f", "example.com"),
        // Another name to the browser, so another site here.
        ("https://www.example.com/", "www.example.com"),
    ] {
        assert_eq!(Site::of(address), host(site), "{address}");
    }
}

#[test]
fn whose_it_cannot_be_told() {
    for address in [
        "",
        "github.com",
        "about:blank",
        "about:srcdoc",
        "data:text/html,https://github.com/",
        "blob:null/5e1f",
        "blob:blob:https://github.com/",
        "https:/github.com",
        "https:github.com",
        "https:///github.com",
        "https://",
        "https://:443/",
        "https://github.com:/",
        "https://github.com:99999999/",
        "https://github.com:4x/",
        "https://gіthub.com/",
        "https://GitHub.com/",
        "HTTPS://github.com/",
        " https://github.com/",
        "https://git hub.com/",
        "https://github.com\\@evil.example.com/",
        "https://github..com/",
        "https://github.com../",
        "https://[::1/",
        "https://[]/",
        "https://%67ithub.com/",
        "javascript:https://github.com",
        "view-source:view-source:https://github.com/",
        "sch eme:x",
        // A browser's own page, which can show a website's text: its reader's view, an error, an extension.
        "net-error://web/",
        "read://https_bank.example.org/?url=https%3A%2F%2Fbank.example.org%2F",
        "reader://bank.example.org/",
        "browser-extension://abcdefgh/viewer.html",
        "resource://pdf.js/web/viewer.html",
        "https://github.com:0/",
        "https://github.com:65536/",
    ] {
        assert_eq!(Site::of(address), Site::Untold, "{address}");
    }
    for address in ["file:///docs/https://github.com", "app://bundle/index.html"] {
        assert_eq!(Site::of(address), Site::Local, "{address}");
    }
}

#[test]
fn a_frame_has_its_own_and_those_around_it() {
    let shop = Place::page("https://shop.example.com/", None);
    let pay = Place::page("https://pay.example.net/", Some(&shop));
    assert_eq!(pay.sites(), [&host("pay.example.net"), &host("shop.example.com")]);
    // A frame of the same site in one of another: all of them, each once.
    let back = Place::page("https://shop.example.com/", Some(&pay));
    assert_eq!(back.sites(), [&host("shop.example.com"), &host("pay.example.net")]);
    // Written by the page around it.
    for own in ["about:srcdoc", "about:srcdoc#x"] {
        assert_eq!(Place::page(own, Some(&shop)).sites(), [&host("shop.example.com")], "{own}");
        assert_eq!(Place::page(own, None).sites(), [&Site::Untold], "{own}");
    }
    // Still loading, or anyone's.
    for other in
        ["", "about:blank", "about:blank#x", "about:blank?about:srcdoc", "data:text/html,Hi", "about:other"]
    {
        assert_eq!(Place::page(other, Some(&shop)).sites()[0], &Site::Untold, "{other}");
    }
    assert!(Place::App.sites().is_empty() && !Place::App.is_page());
    assert_ne!(Place::page("", None), Place::App);
}
