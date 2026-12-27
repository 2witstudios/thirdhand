//! What a picture's file says about itself: its size, and whether it can be seen through.

/// What matters to the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    /// In pixels.
    pub width: u32,
    /// In pixels.
    pub height: u32,
    /// Has an alpha channel, which Apple refuses in screenshots.
    pub alpha: bool,
}

/// Reads the head of a PNG or JPEG.
pub fn read(bytes: &[u8]) -> Option<Picture> {
    png(bytes).or_else(|| jpeg(bytes))
}

fn png(bytes: &[u8]) -> Option<Picture> {
    let rest = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let (width, height) = (four(rest, 8)?, four(rest, 12)?);
    // 4 and 6 are grey and colour with alpha. The others can have one see-through colour, in a `tRNS` chunk.
    let mut alpha = matches!(rest.get(17)?, 4 | 6);
    let mut at = 0;
    while let (Some(length), Some(kind)) = (four(rest, at), rest.get(at + 4..at + 8)) {
        alpha |= kind == b"tRNS";
        if kind == b"IDAT" {
            break;
        }
        at = at.checked_add(length as usize)?.checked_add(12)?;
    }
    (rest.get(4..8)? == b"IHDR").then_some(Picture { width, height, alpha })
}

fn jpeg(bytes: &[u8]) -> Option<Picture> {
    let mut at = bytes.starts_with(&[0xff, 0xd8]).then_some(2)?;
    loop {
        let (mark, kind) = (*bytes.get(at)?, *bytes.get(at + 1)?);
        match (mark, kind) {
            (0xff, 0xff) => at += 1,
            // The frame's head, of whichever kind of JPEG. 0xc4, 0xc8 and 0xcc are something else.
            (0xff, 0xc0..=0xcf) if ![0xc4, 0xc8, 0xcc].contains(&kind) => {
                let height = two(bytes, at + 5)?;
                return Some(Picture { width: two(bytes, at + 7)?, height, alpha: false });
            }
            (0xff, _) => at += 2 + two(bytes, at + 2)? as usize,
            _ => return None,
        }
    }
}

fn four(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn two(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
        let length = u32::try_from(body.len()).unwrap().to_be_bytes();
        [&length, kind, body, &[0; 4]].concat()
    }

    fn head(colour: u8) -> Vec<u8> {
        [&1290_u32.to_be_bytes()[..], &2796_u32.to_be_bytes(), &[8, colour, 0, 0, 0]].concat()
    }

    #[test]
    fn a_png() {
        let start = b"\x89PNG\r\n\x1a\n".to_vec();
        let file = |colour, more: Vec<u8>| [start.clone(), chunk(b"IHDR", &head(colour)), more].concat();
        let plain = Picture { width: 1290, height: 2796, alpha: false };
        assert_eq!(read(&file(2, chunk(b"IDAT", b"xx"))), Some(plain));
        assert_eq!(read(&file(6, vec![])), Some(Picture { alpha: true, ..plain }));
        assert_eq!(read(&file(3, chunk(b"tRNS", b"x"))), Some(Picture { alpha: true, ..plain }));
    }

    #[test]
    fn a_jpeg_with_something_before_its_frame() {
        let mut file = vec![0xff, 0xd8, 0xff, 0xe1, 0, 4, 9, 9, 0xff, 0xc2, 0, 17, 8];
        file.extend([0x0a, 0xec, 0x05, 0x0a, 3]);
        assert_eq!(read(&file), Some(Picture { width: 1290, height: 2796, alpha: false }));
    }

    #[test]
    fn anything_else_or_cut_short() {
        let whole = [b"\x89PNG\r\n\x1a\n".to_vec(), chunk(b"IHDR", &head(2))].concat();
        for n in 0..whole.len() - 11 {
            assert_eq!(read(&whole[..n]), None, "{n}");
        }
        assert_eq!(read(b"GIF89a"), None);
        assert_eq!(read(&[0xff, 0xd8, 0xff, 0xe1, 0xff, 0xff]), None);
    }
}
