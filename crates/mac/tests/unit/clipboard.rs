use super::*;

/// By names alone: no test on a person's Mac looks at the clipboard.
#[test]
fn files_and_promises_are_known_by_their_kinds() {
    let of = |kinds: &[&str]| holds(Some(&kinds.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>()));
    for file in [
        "public.file-url",
        "NSFilenamesPboardType",
        "Apple files promise pasteboard type",
        "com.apple.pasteboard.promised-file-url",
        "com.apple.pasteboard.promised-file-content-type",
        "com.apple.NSFilePromiseItemMetaData",
        "CorePasteboardFlavorType 0x6675726C",
        "CorePasteboardFlavorType 0x68667320",
    ] {
        // A file has its name beside it as text, and often its picture.
        assert_eq!(of(&["public.utf8-plain-text", "public.tiff", file]), Holds::Files, "{file}");
        assert_eq!(of(&["com.apple.flat-rtfd", file]), Holds::Files, "{file}");
    }
    for plain in [
        &["public.utf8-plain-text", "NSStringPboardType"][..],
        &["public.html", "public.rtf", "public.utf16-external-plain-text"],
        &["public.png", "public.tiff", "NeXT TIFF v4.0 pasteboard type"],
        &["public.url", "public.url-name"],
    ] {
        assert_eq!(of(plain), Holds::Plain, "{plain:?}");
    }
    assert_eq!(of(&["public.rtf", "com.apple.flat-rtfd"]), Holds::Unknown);
    assert_eq!((holds(None), of(&[])), (Holds::Unknown, Holds::Unknown));
}
