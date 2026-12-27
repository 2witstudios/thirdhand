//! How the question's window is laid out, and which press on it is which answer.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::Pressed;
use super::keys::Keys;

/// Which buttons it has beside "Don't allow". Whoever asks says so; nothing here adds one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Offer {
    /// "Allow", for what isn't one step.
    Allow,
    /// "Allow once".
    Once,
    /// "Allow once", and "Allow until it closes", which means the program that asked.
    UntilClosed,
}

impl Offer {
    fn buttons(self) -> Vec<(&'static str, Pressed)> {
        let allow = if self == Offer::Allow { "Allow" } else { "Allow once" };
        let mut all = vec![("Don’t allow", Pressed::Dont), (allow, Pressed::Allow)];
        if self == Offer::UntilClosed {
            all.push(("Allow until it closes", Pressed::UntilClosed));
        }
        all
    }
}

/// What is said of the third button, where there is one.
const UNTIL: &str = "“Until it closes” is until the program that asked closes, and at most 12 hours.";

/// How long it has to stand before it can be answered. A click may already be on its way as it appears.
pub(super) const NOT_YET: Duration = Duration::from_millis(700);

pub(super) struct Asking {
    pub(super) heading: String,
    pub(super) words: String,
    /// Where it stands on the screen, and where its buttons are inside.
    pub(super) place: RECT,
    pub(super) buttons: Vec<(RECT, &'static str, Pressed)>,
    pub(super) fonts: (HFONT, HFONT),
    pub(super) margin: i32,
    /// Since when it has stood as it should.
    pub(super) since: Instant,
    pub(super) ready: bool,
    pub(super) down: Option<Pressed>,
    pub(super) answer: Option<Pressed>,
    pub(super) keys: Keys,
}

impl Asking {
    /// The mouse went down or up here. `good` if it was the person's hand, on a window they can see.
    /// Only down and up on the same button is an answer.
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

    pub(super) fn paint(&self, dc: HDC) {
        let (margin, width) = (self.margin, self.place.right - self.place.left);
        let mut r = RECT { left: margin, top: margin, right: width - margin, bottom: self.place.bottom };
        // SAFETY: draws on the surface it was given, in the system's colours, and puts its font back.
        unsafe {
            let _ = SetBkMode(dc, TRANSPARENT);
            for (font, text) in [(self.fonts.0, &self.heading), (self.fonts.1, &self.words)] {
                SetTextColor(dc, COLORREF(GetSysColor(COLOR_WINDOWTEXT)));
                let was = SelectObject(dc, font.into());
                r.top += draw(dc, text, &mut { r }, DT_WORDBREAK) + margin / 2;
                SelectObject(dc, was);
            }
            let was = SelectObject(dc, self.fonts.1.into());
            for (n, (r, name, is)) in self.buttons.iter().enumerate() {
                let (mut r, on) = (*r, self.ready || *is == Pressed::Dont);
                FillRect(dc, &r, GetSysColorBrush(COLOR_BTNFACE));
                FrameRect(dc, &r, GetSysColorBrush(COLOR_BTNSHADOW));
                SetTextColor(dc, COLORREF(GetSysColor(if on { COLOR_BTNTEXT } else { COLOR_GRAYTEXT })));
                draw(dc, name, &mut { r }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                // Where the keyboard is.
                for _ in 0..if self.keys.focused.is_some() && self.keys.on == n { margin / 8 } else { 0 } {
                    let _ = InflateRect(&mut r, 1, 1);
                    FrameRect(dc, &r, GetSysColorBrush(COLOR_HIGHLIGHT));
                }
            }
            SelectObject(dc, was);
        }
    }
}

pub(super) fn draw(dc: HDC, text: &str, r: &mut RECT, how: DRAW_TEXT_FORMAT) -> i32 {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: the text is passed with its length. An & in it is an &.
    unsafe { DrawTextW(dc, &mut text, r, how | DT_NOPREFIX) }
}

/// Where on the screen a part of a window is.
pub(super) fn inside(part: RECT, window: &RECT) -> RECT {
    let (x, y) = (window.left, window.top);
    RECT { left: part.left + x, top: part.top + y, right: part.right + x, bottom: part.bottom + y }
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

/// Everything about the window but the window.
/// `last` is the last of the keys that lead to it.
pub(super) fn plan(heading: &str, words: &str, offer: Offer, last: Option<VIRTUAL_KEY>) -> Asking {
    // SAFETY: takes nothing.
    let dpi = unsafe { GetDpiForSystem() }.max(96) as i32;
    let px = |n: i32| n * dpi / 96;
    let (margin, width) = (px(20), px(460));
    let fonts = (font(dpi, true), font(dpi, false));
    let words = if offer == Offer::UntilClosed { format!("{words}\n{UNTIL}") } else { words.to_owned() };
    let mut height = margin;
    let mut buttons = Vec::new();
    // SAFETY: measures on the screen's own surface, which is given back.
    unsafe {
        let dc = GetDC(None);
        for (font, text) in [(fonts.0, heading), (fonts.1, words.as_str())] {
            let was = SelectObject(dc, font.into());
            let mut r = RECT { left: margin, top: 0, right: width - margin, bottom: 0 };
            height += draw(dc, text, &mut r, DT_WORDBREAK | DT_CALCRECT) + margin / 2;
            SelectObject(dc, was);
        }
        // From the right, each as wide as its words need.
        let was = SelectObject(dc, fonts.1.into());
        let mut right = width - margin;
        for (name, is) in offer.buttons().into_iter().rev() {
            let mut r = RECT::default();
            draw(dc, name, &mut r, DT_SINGLELINE | DT_CALCRECT);
            let left = right - (r.right + margin).max(px(110));
            buttons.push((RECT { left, top: height, right, bottom: height + px(34) }, name, is));
            right = left - margin / 2;
        }
        buttons.reverse();
        SelectObject(dc, was);
        ReleaseDC(None, dc);
    }
    let mut screen = RECT::default();
    // SAFETY: writes to a structure of ours.
    let _ = unsafe {
        let how = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut screen).cast()), how)
    };
    let left = (screen.left + screen.right - width) / 2;
    let top = screen.top + (screen.bottom - screen.top - height).max(0) / 4;
    let place = RECT { left, top, right: left + width, bottom: top + height + px(34) + margin };
    let heading = heading.to_owned();
    let since = Instant::now();
    let (down, answer, keys) = (None, None, Keys::new(last));
    Asking { heading, words, place, buttons, fonts, margin, since, ready: false, down, answer, keys }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every point of the window that answers, with what it answers.
    fn answers(offer: Offer, good: bool, old: bool) -> Vec<((i32, i32), Pressed)> {
        let mut a = plan("Let an agent do this in Mail?", "Click “Send”.", offer, None);
        if old {
            a.since = Instant::now().checked_sub(NOT_YET * 2).unwrap();
        }
        let (wide, high) = (a.place.right - a.place.left, a.place.bottom - a.place.top);
        let all = (0..high).step_by(3).flat_map(|y| (0..wide).step_by(3).map(move |x| (x, y)));
        all.filter_map(|at| {
            a.press(true, at, good);
            a.press(false, at, good);
            a.answer.take().map(|answer| (at, answer))
        })
        .collect()
    }

    #[test]
    fn the_third_button_is_there_only_if_asked_for() {
        for offer in [Offer::Allow, Offer::Once] {
            let a = plan("Let an agent do this in Mail?", "Click “Send”.", offer, None);
            assert!(a.buttons.len() == 2 && !a.words.contains("12 hours"));
            assert!(answers(offer, true, true).iter().all(|(_, is)| *is != Pressed::UntilClosed));
        }
        let a = plan("Let an agent do this in Mail?", "Click “Send”.", Offer::UntilClosed, None);
        assert!(a.words.contains("at most 12 hours"));
        let names: Vec<_> = a.buttons.iter().map(|(_, name, _)| *name).collect();
        assert_eq!(names, ["Don’t allow", "Allow once", "Allow until it closes"]);
        // All of them inside, none over another.
        assert!(a.buttons[0].0.left >= a.margin, "{:?}", a.buttons);
        assert!(a.buttons.windows(2).all(|two| two[0].0.right < two[1].0.left), "{:?}", a.buttons);
    }

    #[test]
    fn only_its_own_press_is_until_it_closes() {
        let all = Offer::UntilClosed;
        let a = plan("Let an agent do this in Mail?", "Click “Send”.", all, None);
        let own = a.buttons[2].0;
        let on = |(x, y): (i32, i32)| x >= own.left && x < own.right && y >= own.top && y < own.bottom;
        let found = answers(all, true, true);
        assert!(found.iter().any(|(_, is)| *is == Pressed::UntilClosed));
        assert!(found.iter().all(|(at, is)| (*is == Pressed::UntilClosed) == on(*at)));
        // Not the person's hand, or too soon.
        assert!(answers(all, false, true).is_empty() && answers(all, true, false).is_empty());
        // Begun on one button and ended on another.
        let mut a = Asking { since: Instant::now().checked_sub(NOT_YET * 2).unwrap(), ..a };
        let middle = |r: RECT| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        for (from, to) in [(1, 2), (2, 1), (0, 2), (2, 0)] {
            let (from, to) = (middle(a.buttons[from].0), middle(a.buttons[to].0));
            a.press(true, from, true);
            a.press(false, to, true);
            assert_eq!(a.answer, None);
        }
    }
}
