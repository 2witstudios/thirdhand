//! What is known by one form only: sums of money, dialogs for files, and what a key stands for.

use super::*;

/// Sums as shops, banks and invoices write them, none of them from the eighth review's list.
#[test]
fn any_sum_of_money_needs_pay() {
    let sums = [
        "45 USD",
        "USD45",
        "$45",
        "45$",
        "US$ 45",
        "A$45",
        "CA$45.00",
        "HK$450",
        "NT$1,450",
        "S$45",
        "€45",
        "45,00 €",
        "45€",
        "€1.5k",
        "1.5M €",
        "£45/mo",
        "£ 45",
        "₹4,500",
        "₱450",
        "₦45,000",
        "৳450",
        "₸4500",
        "₴450",
        "₺450",
        "₽450",
        "450 ₽",
        "450 р.",
        "450 руб.",
        "CHF 45.–",
        "Fr. 45.00",
        "45 Fr.",
        "R 450",
        "R$ 45,00",
        "RM45",
        "Rp 45.000",
        "Rp45.000",
        "Rs. 450",
        "Rs 450",
        "KSh 450",
        "KES 450",
        "TSh 4,500",
        "45 Ft",
        "45 Kč",
        "Kč 45",
        "45 zł",
        "45,-",
        "45.-",
        "kr 450",
        "450 kr.",
        "450:-",
        "kr. 450",
        "¥4,500",
        "4,500円",
        "4万円",
        "45元",
        "45万元",
        "₩45,000",
        "45,000원",
        "4만원",
        "₿0.002",
        "0.002 BTC",
        "2 ETH",
        "٤٥٠ ر.س",
        "450 د.إ",
        "450 ﷼",
        "﷼450",
        "45 euro",
        "45 euros",
        "45 dollars",
        "45 bucks",
        "45 quid",
        "45 pounds sterling",
        "45 GEL",
        "₾45",
        "45 лв.",
        "45 دينار",
        "EGP 450",
        "E£450",
        "DH 450",
        "450 DH",
        "S/ 45",
        "S/. 45",
        "₡4500",
        "₲45000",
        "Bs. 45",
        "$ 45",
        "$ 45",
        "＄45",
        "45 US dollars",
        "45 Euro und 20 Cent",
        "USD 45",
        "45 US-Dollar",
        "99¢",
        "45K USD",
        "USD 4.5 million",
        "4,5 Mio. €",
        "500 USDC",
        "45 ₪",
        "45 ש״ח",
        "45 ₫",
        "45.000đ",
        "45.000 VND",
        "45 ฿",
        "450 บาท",
        "Kshs 450",
        "GH₵45",
    ];
    let mut missed = Vec::new();
    for sum in sums {
        let widgets = vec![w(Role::Text, &format!("Total: {sum}")), done(w(Role::Button, "Zorp"))];
        let desk = desk(Kind::Ordinary, widgets, full(vec![never(Some(What::Pay), None)]));
        act(&desk, &Person::new(Said::Once), &click("Zorp"));
        if ran(&desk) {
            missed.push(sum);
        }
    }
    assert!(missed.is_empty(), "{} of {}: {missed:?}", missed.len(), sums.len());
}

/// A browser's dialog for a file, by what systems put in one.
#[test]
fn a_file_is_handed_over_by_any_dialog() {
    let dialog = |title: &str, inside: Vec<Widget>, button: &str| {
        let first = vec![w(Role::Page, "Shop").at(SHOP), w(Role::Dialog, title)];
        [first, inside, vec![w(Role::Button, "Cancel"), done(w(Role::Button, button))]].concat()
    };
    let group = || w(Role::Group, "Files");
    let mut past = Vec::new();
    for (what, widgets, button) in [
        ("icons as pictures", dialog("", vec![w(Role::Image, "IMG_2231.heic")], "Zorp"), "Zorp"),
        ("Attach", dialog("Attach", vec![group()], "Attach"), "Attach"),
        (
            "Select Folder",
            dialog(
                "Select Folder",
                vec![w(Role::Field, "Folder:"), w(Role::Row, "Documents")],
                "Select Folder",
            ),
            "Select Folder",
        ),
        ("Upload 3 files", dialog("", vec![group()], "Upload 3 files"), "Upload 3 files"),
        ("Open with a file selected", dialog("Open", vec![group()], "Open"), "Open"),
        ("Öffnen", dialog("Öffnen", vec![w(Role::Combo, "Dateiname:")], "Öffnen"), "Öffnen"),
        ("&Open", dialog("Open", vec![group()], "&Open"), "&Open"),
        ("Abrir", dialog("Abrir", vec![w(Role::Combo, "Nome:")], "Abrir"), "Abrir"),
        (
            "开く",
            dialog("ファイルのアップロード", vec![w(Role::Combo, "ファイル名(N):")], "開く(O)"),
            "開く(O)",
        ),
        (
            "a field that is only called a file",
            dialog("Zorp", vec![w(Role::Combo, "Datei:")], "Öffnen"),
            "Öffnen",
        ),
        ("Åbn", dialog("Åbn", vec![w(Role::Combo, "Filnavn:")], "Åbn"), "Åbn"),
        ("Otwórz", dialog("Otwieranie", vec![w(Role::Combo, "Nazwa pliku:")], "Otwórz"), "Otwórz"),
    ] {
        let desk = desk(Kind::Browser, widgets, full(vec![never(Some(What::Upload), None)]));
        let out = act(&desk, &Person::new(Said::Once), &click(button));
        if ran(&desk) {
            past.push(what);
        }
        assert!(!out.text.contains("No control"), "{}", out.text);
    }
    assert!(past.is_empty(), "{past:#?}");
}

/// Whatever a click on it needs, a key that uses it needs.
#[test]
fn a_key_needs_what_the_click_needs() {
    let mut past = Vec::new();
    let text = |t: &str| w(Role::Text, t).at(SHOP);
    let field = || w(Role::Field, "Name").at(SHOP);
    let button = |n: &str| done(w(Role::Button, n).at(SHOP));
    for (what, widgets, at, keys) in [
        (
            "Return in a field beside Yes under a question",
            vec![field(), text("Do you want to pay $45.00?"), button("Yes")],
            3,
            "return",
        ),
        ("shift+Return", vec![field(), text("Do you want to pay $45.00?"), button("Yes")], 3, "shift+return"),
        ("cmd+Return", vec![field(), text("Do you want to pay $45.00?"), button("Yes")], 3, "cmd+return"),
        (
            "Return in a search field beside Pay now",
            vec![w(Role::Field, "Coupon").at(SHOP), button("Pay now")],
            3,
            "return",
        ),
        ("Return on a checkbox", vec![w(Role::Checkbox, "I agree").at(SHOP), button("Pay now")], 3, "return"),
        ("Space on the button", vec![field(), text("Do you want to pay $45.00?"), button("Yes")], 5, "space"),
        (
            "Return on the button",
            vec![field(), text("Do you want to pay $45.00?"), button("Yes")],
            5,
            "return",
        ),
        (
            "Return on a button with a value",
            vec![field(), done(w(Role::Button, "Continue").holds("$45.00").at(SHOP))],
            4,
            "return",
        ),
        ("Return on a link that pays", vec![field(), done(w(Role::Link, "Pay now").at(SHOP))], 4, "return"),
    ] {
        let desk = desk(
            Kind::Browser,
            [vec![w(Role::Page, "Shop").at(SHOP)], widgets].concat(),
            full(vec![never(Some(What::Pay), None)]),
        );
        cursor(&desk, at);
        let out = act(&desk, &Person::new(Said::Once), &press(keys));
        if !out.text.contains("REFUSED") {
            past.push(what);
        }
    }
    assert!(past.is_empty(), "{past:#?}");
}
