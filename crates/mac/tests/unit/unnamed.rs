use super::is_half;

#[test]
fn a_text_that_is_no_address_of_the_page_was_typed() {
    let page = Some("https://www.example.com/a%20b/c");
    for (text, shown, half) in [
        ("example.com", Some("https://www.example.com/"), false),
        ("https://www.example.com", Some("https://www.example.com/"), false),
        ("127.0.0.1:80/page", Some("http://127.0.0.1:80/page"), false),
        ("example.com/a b/c", page, false),
        ("bücher.example", Some("https://xn--bcher-kva.example/"), false),
        ("", Some("chrome://newtab/"), false),
        ("qq", None, false),
        ("qq", page, true),
        ("example.co", Some("https://www.example.com/"), true),
        ("example.com/other", page, true),
    ] {
        assert_eq!(is_half(text, shown), half, "{text:?} over {shown:?}");
    }
}
