//! The window's words, drawn and measured.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::*;
use objc2_core_foundation::{CGFloat, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSString};

pub(super) fn head() -> Retained<NSFont> {
    NSFont::boldSystemFontOfSize(15.0)
}

pub(super) fn plain() -> Retained<NSFont> {
    NSFont::systemFontOfSize(13.0)
}

fn style(font: &NSFont, color: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
    // SAFETY: names that AppKit defines and never changes.
    let names = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    NSDictionary::from_slices(&names, &[font.as_ref(), color.as_ref()])
}

pub(super) fn write(text: &str, r: CGRect, font: &NSFont, color: &NSColor) {
    let how = NSStringDrawingOptions::UsesLineFragmentOrigin;
    // SAFETY: the style has a font and a color under the names for these.
    unsafe {
        NSString::from_str(text).drawWithRect_options_attributes_context(
            r,
            how,
            Some(&style(font, color)),
            None,
        );
    }
}

pub(super) fn measure(text: &str, wide: CGFloat, font: &NSFont) -> CGSize {
    let how = NSStringDrawingOptions::UsesLineFragmentOrigin;
    let most = CGSize::new(wide, CGFloat::MAX);
    // SAFETY: as in `write`.
    let r = unsafe {
        NSString::from_str(text).boundingRectWithSize_options_attributes_context(
            most,
            how,
            Some(&style(font, &NSColor::labelColor())),
            None,
        )
    };
    CGSize::new(r.size.width.ceil(), r.size.height.ceil())
}

/// Has a screen reader say it, if one is on.
pub(super) fn read_out(text: &str) {
    let Some(main) = MainThreadMarker::new() else { return };
    // SAFETY: names that AppKit defines and never changes. The words are text, as the first of them asks for.
    unsafe {
        let what = NSDictionary::from_slices::<NSString>(
            &[NSAccessibilityAnnouncementKey],
            &[NSString::from_str(text).as_ref()],
        );
        NSAccessibilityPostNotificationWithUserInfo(
            NSApplication::sharedApplication(main).as_ref(),
            NSAccessibilityAnnouncementRequestedNotification,
            Some(&what),
        );
    }
}
