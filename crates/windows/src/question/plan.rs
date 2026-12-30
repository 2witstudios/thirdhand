//! How the question's window is laid out, and which press on it is which answer.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::Pressed;

/// How long it has to stand before it can be answered. A click may already be on its way as it appears.
pub(super) const NOT_YET: Duration = Duration::from_millis(700);

/// Also inside a word that is longer than a line. The end of a website's name says whose it is.
pub(super) const LINES: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0);

pub(super) struct Asking {
    pub(super) heading: String,
    pub(super) words: String,
    /// Where it stands on the screen, and where its buttons are inside.
    pub(super) place: RECT,
    /// Whether all of it is on the screen. Else nobody is asked.
    pub(super) whole: bool,
    pub(super) buttons: Vec<(RECT, String, Pressed)>,
    pub(super) fonts: (HFONT, HFONT),
    pub(super) margin: i32,
    /// Since when it has stood as it should.
    pub(super) since: Instant,
    pub(super) ready: bool,
    pub(super) down: Option<Pressed>,
    pub(super) answer: Option<Pressed>,
}

impl Asking {
    /// The mouse went down or up here. `good` if it was the person's hand, on a window they can see. Only down and up on
    /// the same button is an answer.
    pub(super) fn press(&mut self, down: bool, (x, y): (i32, i32), good: bool) {
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        let on = self.buttons.iter().find(|(r, ..)| inside(r)).map(|(.., is)| *is);
        let on = on.filter(|_| good && self.since.elapsed() > NOT_YET);
        if down {
            self.down = on;
        } else if self.down.take() == on && on.is_some() {
            self.answer = on;
        }
    }
}

pub(super) fn draw(dc: HDC, text: &str, r: &mut RECT, how: DRAW_TEXT_FORMAT) -> i32 {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the text is passed with its length. An & in it is an &.
    unsafe { DrawTextW(dc, &mut text, r, how | DT_NOPREFIX) }
}

/// The system's font for messages, plain or as a heading.
fn font(dpi: i32, heading: bool) -> HFONT {
    let size = if heading { 15 } else { 11 };
    let weight = if heading { FW_SEMIBOLD } else { FW_NORMAL }.0 as i32;
    let (set, out, clip) = (DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS);
    let height = -size * dpi / 72;
    // SAFETY: takes numbers and a name.
    unsafe {
        CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, set, out, clip, CLEARTYPE_QUALITY, 0, w!("Segoe UI"))
    }
}

/// Whether a window of this size is all inside: at 200 % a small screen is too narrow for it, too.
fn holds(screen: &RECT, width: i32, height: i32) -> bool {
    width <= screen.right - screen.left && height <= screen.bottom - screen.top
}

/// Everything about the window but the window.
pub(super) fn plan(heading: &str, words: &str, buttons: &[(&str, Pressed)]) -> Asking {
    // SAFETY: takes nothing.
    let dpi = unsafe { GetDpiForSystem() }.max(96) as i32;
    let px = |n: i32| n * dpi / 96;
    let (margin, width) = (px(20), px(460));
    let fonts = (font(dpi, true), font(dpi, false));
    let (mut height, mut widths) = (margin, Vec::new());
    // SAFETY: measures on the screen's own surface, which is given back.
    unsafe {
        let dc = GetDC(None);
        for (font, text) in [(fonts.0, heading), (fonts.1, words)] {
            let was = SelectObject(dc, font.into());
            let mut r = RECT { left: margin, top: 0, right: width - margin, bottom: 0 };
            height += draw(dc, text, &mut r, LINES | DT_CALCRECT) + margin / 2;
            SelectObject(dc, was);
        }
        let was = SelectObject(dc, fonts.1.into());
        for (name, _) in buttons {
            let mut r = RECT::default();
            draw(dc, name, &mut r, DT_SINGLELINE | DT_CALCRECT);
            widths.push((r.right + margin).max(px(120)));
        }
        SelectObject(dc, was);
        ReleaseDC(None, dc);
    }
    let (high, gap) = (px(34), margin / 2);
    let mut placed = Vec::new();
    // Three in a row, against the right edge.
    for (row, widths) in buttons.chunks(3).zip(widths.chunks(3)) {
        let mut left = width - margin + gap - widths.iter().map(|wide| wide + gap).sum::<i32>();
        for ((name, is), wide) in row.iter().zip(widths) {
            let r = RECT { left, top: height, right: left + wide, bottom: height + high };
            placed.push((r, (*name).to_owned(), *is));
            left += wide + gap;
        }
        height += high + gap;
    }
    debug_assert!(placed.iter().all(|(r, ..)| r.left >= margin), "a row is wider than the window");
    height += margin - gap;
    let mut screen = RECT::default();
    // SAFETY: writes to a structure of ours.
    let _ = unsafe {
        let how = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut screen).cast()), how)
    };
    let left = (screen.left + screen.right - width) / 2;
    let top = screen.top + (screen.bottom - screen.top - height).max(0) / 4;
    Asking {
        heading: heading.to_owned(),
        words: words.to_owned(),
        place: RECT { left, top, right: left + width, bottom: top + height },
        // Windows measures a text that is far longer as nothing.
        whole: holds(&screen, width, height) && heading.len() + words.len() < 20_000,
        buttons: placed,
        fonts,
        margin,
        since: Instant::now(),
        ready: false,
        down: None,
        answer: None,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/question_plan.rs"]
mod tests;
