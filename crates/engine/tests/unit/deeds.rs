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
        "立即加入会员",
        "立即参加",
        "马上退会",
        "请接受邀请",
        "立即确认",
        "Confirm booking",
        "Get yours for $45",
        "Remove watermark tutorial",
        "I agree",
        "Checkout $45",
        "Quick transfer",
        "Move to trash",
        "P a y",
        "Go to checkout",
        "Why wait? Pay now",
        "Pro plan, $20/month, upgrade",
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
        "The history of trade",
        "How do I delete my account?",
        "Felt tip pens, 12 pack, £4.99",
        "",
    ] {
        assert!(!acts(name), "{name}");
    }
}
