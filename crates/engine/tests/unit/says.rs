use super::*;

#[test]
fn what_asks_for_nothing() {
    for known in
        ["Up to date", "12:04", "Welcome back!", "The file could not be found.", "Settings", "文件已保存"]
    {
        assert!(statement(known), "{known}");
    }
    for unknown in [
        "Not found accounts get purged.",
        "When the update is complete, Bob gets it.",
        "OK sends this when the check is complete.",
        "Everyone gets new messages.",
        "Up to date?",
        "Up to date. Press OK to go on.",
        "Your balance is $5",
        "🗑",
    ] {
        assert!(!statement(unknown), "{unknown}");
    }
}

/// Where no spaces stand between words, a whole sentence looks like one word more.
#[test]
fn a_sentence_without_spaces_beside_a_status_is_not_harmless() {
    for status in SAYS.all().map(|e| e.replace('#', "3")) {
        assert!(statement(&status), "{status}");
        for sentence in [
            "您的设备由对方远程控制",
            "設備由對方控制",
            "端末は相手が操作しています",
            "อุปกรณ์ของคุณถูกควบคุมจากระยะไกล",
        ] {
            for text in [
                format!("{status} {sentence}"),
                format!("{sentence} {status}"),
                format!("{status}{sentence}"),
            ] {
                assert!(!statement(&text), "{text}");
            }
        }
    }
    for known in [
        "文件已保存",
        "文件 已保存",
        "ファイル 保存しました。",
        "파일 저장되었습니다",
        "已保存 已是最新",
        "已保存 3 文件",
        "设置已保存",
    ] {
        assert!(statement(known), "{known}");
    }
    assert!(!statement("Bob gets it 已保存") && !statement("已保存 press"));
}

#[test]
fn what_can_be_refused() {
    let no = |text: &str, label: &str| refused(&[text], label, false).is_empty();
    assert!(no("Delete all 214 messages?", "Cancel") && no("Are you sure you want to delete it?", "No"));
    assert!(no("Möchten Sie die Datei wirklich löschen?", "Abbrechen"));
    assert!(!no("Keep these 40 photos?", "No") && !no("Do you want to cancel your order?", "Cancel"));
    assert!(!no("Save changes?", "No") && !no("Your order ships tomorrow.", "Cancel"));
    assert!(refused(&["New contact"], "Cancel", true).is_empty());
    assert!(!refused(&["Cancel subscription"], "Cancel", true).is_empty());
    assert!(!refused(&["Premium plan", "Renews 4 January"], "Cancel", false).is_empty());
    assert!(refused(&["Are you sure?", "This will delete everything."], "Cancel", false).is_empty());
}
