use super::*;

/// By names alone: no test on a person's computer looks at the clipboard.
#[test]
fn files_and_promises_are_known_by_their_formats() {
    let of = |all: &[(u32, &str)]| {
        holds(Some(&all.iter().map(|(n, name)| (*n, (*name).to_owned())).collect::<Vec<_>>()))
    };
    let (text, picture) = ((13, ""), (8, ""));
    for file in [
        (15, ""),
        (0xC0A1, "FileGroupDescriptorW"),
        (0xC0A2, "FileGroupDescriptor"),
        (0xC0A3, "FileContents"),
        (0xC0A4, "FileNameW"),
        (0xC0A5, "Shell IDList Array"),
        (0xC0A6, "application/x-moz-file-promise"),
        // Windows takes a name in any spelling, and gives back that of whoever used it first.
        (0xC0A1, "filegroupdescriptorw"),
        (0xC0A4, "FILENAMEW"),
        (0xC0A5, "shell idlist array"),
    ] {
        // A file often has its name beside it as text, or its picture.
        assert_eq!(of(&[text, picture, file]), Holds::Files, "{file:?}");
        assert_eq!(of(&[(0xC0FF, ""), file]), Holds::Files, "{file:?} beside one that isn't told");
    }
    for plain in [
        &[text, (1, ""), (16, ""), (7, "")][..],
        &[
            text,
            (0xC0B1, "HTML Format"),
            (0xC0B2, "Rich Text Format"),
            (0xC0B3, "Chromium internal source URL"),
        ],
        &[picture, (0xC0B4, "PNG"), (2, ""), (17, "")],
    ] {
        assert_eq!(of(plain), Holds::Plain, "{plain:?}");
    }
    assert_eq!(of(&[text, (0xC0FF, "")]), Holds::Unknown, "a name that isn't told");
    assert_eq!((holds(None), of(&[])), (Holds::Unknown, Holds::Unknown));
}
