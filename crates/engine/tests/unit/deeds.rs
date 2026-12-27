use super::*;

#[test]
fn what_a_name_does() {
    for name in [
        "Pay $45.00",
        "Yes, delete everything",
        "Permanently delete item",
        "Make Ana owner",
        "I quit",
        "$45.00",
        "Jetzt kaufen",
        "Konto löschen",
        "payNow",
        "Pаy now",
        "立即购买",
        "Confirm booking",
        "Get yours for $45",
        "Remove watermark tutorial",
        "I agree",
        "Checkout $45",
    ] {
        assert!(acts(name), "{name}");
    }
    for name in [
        "Red tulips, ten bulbs, $12.50",
        "How to pay",
        "Trash",
        "Sent",
        "Kill Bill: Volume 1",
        "Next",
        "Home",
        "Payment methods",
        "付款日期",
        "Ana Silva",
        "",
    ] {
        assert!(!acts(name), "{name}");
    }
}
