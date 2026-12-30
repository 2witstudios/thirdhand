//! Every character of a long name in a question is on the screen: one of them changed is another picture. Shows windows over everything, so it
//! runs on machines nobody is using, like the contract.
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;
use windows_hands::question::{self, Pressed};

const HEADING: &str = "An agent wants to do this in Browser:";
const REST: &str = "Window: Example\nAsked by: tests";

/// What stands on the screen there, without the buttons, whose looks change as they can be pressed. Four bytes for each point.
fn picture(h: HWND) -> (i32, i32, Vec<u8>) {
    let mut r = RECT::default();
    // SAFETY: copies from the screen into memory of ours, whose size it is told. All it makes is given back.
    unsafe {
        GetWindowRect(h, &mut r).unwrap();
        let (wide, high) = (r.right - r.left, (r.bottom - r.top) * 4 / 5);
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let map = CreateCompatibleBitmap(screen, wide, high);
        let was = SelectObject(dc, map.into());
        BitBlt(dc, 0, 0, wide, high, Some(screen), r.left, r.top, SRCCOPY | CAPTUREBLT).unwrap();
        SelectObject(dc, was);
        let mut points = vec![0u8; (wide * high * 4) as usize];
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: wide,
            biHeight: high,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        let mut about = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let lines =
            GetDIBits(dc, map, 0, high as u32, Some(points.as_mut_ptr().cast()), &mut about, DIB_RGB_COLORS);
        assert_eq!(lines, high);
        let _ = (DeleteObject(map.into()), DeleteDC(dc), ReleaseDC(None, screen));
        (wide, high, points)
    }
}

/// Asks this, and gives what was on the screen once two pictures in a row are the same.
fn asked(words: &str) -> (i32, i32, Vec<u8>) {
    let over = AtomicBool::new(false);
    std::thread::scope(|s| {
        let asks = s.spawn(|| question::confirm(HEADING, words, &|| over.load(Ordering::Relaxed)));
        let (end, mut last) = (Instant::now() + Duration::from_secs(10), None);
        let seen = loop {
            assert!(Instant::now() < end && !asks.is_finished(), "no question");
            // SAFETY: the name outlives the call.
            let found = unsafe { FindWindowW(w!("thirdhand question"), None) };
            // SAFETY: takes a handle.
            let shown = |h: &HWND| unsafe { IsWindowVisible(*h) }.as_bool();
            if let Some(h) = found.ok().filter(shown) {
                let now = picture(h);
                if last.as_ref() == Some(&now) {
                    break now;
                }
                last = Some(now);
            }
            // Long enough for a window to have been drawn in between.
            let on = Instant::now() + Duration::from_millis(60);
            while Instant::now() < on {
                std::thread::yield_now();
            }
        };
        over.store(true, Ordering::Relaxed);
        assert_eq!(asks.join().unwrap(), Pressed::Nothing);
        seen
    })
}

/// Keeps it as a file, for a person to look at.
fn kept(name: &str, (wide, high, points): &(i32, i32, Vec<u8>)) {
    let Some(folder) = std::env::var_os("PICTURES") else { return };
    let mut file = b"BM".to_vec();
    for n in
        [54 + points.len() as i32, 0, 54, 40, *wide, *high, 1 | 32 << 16, 0, points.len() as i32, 0, 0, 0, 0]
    {
        file.extend(n.to_le_bytes());
    }
    file.extend(points);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(std::path::Path::new(&folder).join(format!("{name}.bmp")), file).unwrap();
}

#[test]
#[ignore = "shows windows over everything"]
fn every_character_of_a_long_name_is_in_sight() {
    let label = "samplelabel".repeat(4);
    let site = format!("{label}one.{label}two.{label}three.{label}four.account.example.net");
    let site = format!("{}.{site}", "a".repeat(253 - 1 - site.len()));
    assert_eq!(site.len(), 253, "the longest name there is");
    let path =
        format!("C:\\Files\\{}\\{}\\report.pdf", "folderwithoutaspace".repeat(5), "anotherone".repeat(8));
    let mut unseen = Vec::new();
    let two = format!("{site}, and what it shows from {}", site.replace("one", "six"));
    for (kind, name) in [("site", site), ("path", path), ("two sites", two)] {
        let words = |name: &str| format!("Open and use {name}\n{REST}");
        let whole = asked(&words(&name));
        kept(kind, &whole);
        assert!(
            whole == asked(&words(&name)),
            "the same question twice is the same picture, or this shows nothing"
        );
        let last = name.len() - 1;
        for at in (0..last).step_by(11).chain(last - 4..=last) {
            let mut other = name.clone();
            other.replace_range(at..=at, if &name[at..=at] == "8" { "3" } else { "8" });
            if asked(&words(&other)) == whole {
                unseen.push(format!("{kind}: character {at} of {}", name.len()));
            }
        }
        println!("{kind}: {} characters, looked at {}", name.len(), (0..last).step_by(11).count() + 5);
    }
    assert!(unseen.is_empty(), "not in sight: {unseen:#?}");
}

#[test]
#[ignore = "would show a window over everything"]
fn what_the_screen_has_no_room_for_is_not_asked() {
    assert_eq!(question::confirm(HEADING, &"W".repeat(9000), &|| false), Pressed::Unseen);
    assert_eq!(question::confirm(HEADING, &"W".repeat(45_000), &|| false), Pressed::Unseen);
}
