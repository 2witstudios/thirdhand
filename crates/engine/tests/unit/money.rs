use super::*;

#[test]
fn sums_of_money() {
    assert_eq!(amounts("Send a and transfer $9,000 to Bob for 5 €."), ["$9,000", "5 €"]);
    assert!(amounts("5 items, $ sign").is_empty());
    assert_eq!(amounts("1 000 SEK, EUR 12 500 or 3 900 kr"), ["1 000 SEK", "EUR 12 500", "3 900 kr"]);
    assert_eq!(amounts("₿ 2, KES 4,900, 1.200,- and 5 pounds"), ["₿ 2", "KES 4,900", "1.200,-", "5 pounds"]);
    for (text, sum) in [
        ("USD45", "USD45"),
        ("1.5M €", "1.5M €"),
        ("4,5 Mio. €", "4,5 Mio. €"),
        ("合计45万元确认", "45万元"),
        ("450 р.", "450 р"),
        ("Fr. 45.00", "Fr. 45.00"),
        ("45 US-Dollar", "45 US-Dollar"),
        ("$5–10", "$5–10"),
    ] {
        assert_eq!(amounts(text), [sum], "{text}");
    }
    for none in [
        "Won 3 of 5",
        "all 214 messages",
        "try 3 times",
        "12:30 - 14:00",
        "R2 2024",
        "top 10",
        "Fr. 3. Mai",
        "4K TV",
        "45 m",
        "MP3 2",
    ] {
        assert!(amounts(none).is_empty(), "{none}: {:?}", amounts(none));
    }
}
