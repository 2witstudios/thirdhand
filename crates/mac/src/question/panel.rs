//! The window itself. All of this is on the main thread.

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_core_foundation::{CGFloat, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGEvent, CGEventField};
use objc2_foundation::{NSDictionary, NSString};

use super::sight::{covered, on_a_screen, place};
use super::{Buttons, Key, Pressed, Shared, Stand, tell};
use crate::clock;

const WIDTH: CGFloat = 480.0;
const MARGIN: CGFloat = 20.0;
const HIGH: CGFloat = 30.0;
/// Above every ordinary window, menu and panel, and the Dock.
const LEVEL: NSWindowLevel = NSScreenSaverWindowLevel;

thread_local! {
    static ASKING: RefCell<Option<Retained<Panel>>> = const { RefCell::new(None) };
}

struct Asking {
    heading: String,
    words: String,
    /// Where the words begin.
    below: CGFloat,
    buttons: RefCell<Buttons>,
    shared: Shared,
}

define_class!(
    // SAFETY: a panel asks nothing of those that build on it, and this one has no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "ThirdhandQuestion"]
    #[ivars = std::cell::Cell<CGRect>]
    struct Panel;

    impl Panel {
        // One without a frame wouldn't get the keys otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

define_class!(
    // SAFETY: a view asks nothing of those that build on it, and this one has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ThirdhandQuestionView"]
    #[ivars = Asking]
    struct View;

    impl View {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.mouse(true, event);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.mouse(false, event);
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            self.key(event);
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: CGRect) {
            self.draw();
        }
    }
);

/// Whether the person did this with a device of their own. macOS notes with each event which program made it,
/// whatever that program writes there itself, and none for a device.
fn by_hand(event: &NSEvent) -> bool {
    event
        .CGEvent()
        .is_some_and(|e| CGEvent::integer_value_field(Some(&e), CGEventField::EventSourceUnixProcessID) == 0)
}

impl View {
    fn stands(&self) -> bool {
        self.window().is_some_and(|w| w.downcast_ref::<Panel>().is_some_and(Panel::stands))
    }

    fn mouse(&self, down: bool, event: &NSEvent) {
        let at = self.convertPoint_fromView(event.locationInWindow(), None);
        let (hand, stands) = (by_hand(event), self.stands());
        let said = {
            let mut buttons = self.ivars().buttons.borrow_mut();
            if let (true, Some(n)) = (!hand || !stands, buttons.at(at)) {
                let why = if hand { "it was covered or moved" } else { "a program made it" };
                clock::trace(&format!("question: a click on “{}” doesn't count: {why}", buttons.all[n].1));
            }
            buttons.mouse(down, at, hand && stands, clock::now())
        };
        self.said(said);
    }

    fn key(&self, event: &NSEvent) {
        let held = event.modifierFlags();
        let with = |flags| held.intersects(flags);
        let more = with(
            NSEventModifierFlags::Command | NSEventModifierFlags::Control | NSEventModifierFlags::Option,
        );
        let key = match event.keyCode() {
            _ if more => Key::Other,
            36 | 76 => Key::Return,
            53 => Key::Escape,
            49 => Key::Space,
            48 => Key::Tab { back: with(NSEventModifierFlags::Shift) },
            _ => Key::Other,
        };
        let hand = by_hand(event);
        if !hand {
            clock::trace(&format!("question: a key doesn't count: a program made it ({key:?})"));
        }
        // One that is held down is an answer only as it goes down.
        if event.isARepeat() {
            return;
        }
        let good = hand && self.stands();
        let (said, chosen) = {
            let mut buttons = self.ivars().buttons.borrow_mut();
            (buttons.key(key, good, clock::now()), buttons.all[buttons.chosen].1)
        };
        if good && matches!(key, Key::Tab { .. }) {
            read_out(chosen);
        }
        self.said(said);
    }

    fn said(&self, said: Option<Pressed>) {
        if let Some(said) = said {
            tell(&self.ivars().shared, Stand::Over(said));
        }
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let Asking { heading, words, below, buttons, .. } = self.ivars();
        let bounds = self.bounds();
        NSColor::windowBackgroundColor().setFill();
        NSRectFill(bounds);
        let wide = bounds.size.width - 2.0 * MARGIN;
        let text = |text: &str, top, font: &NSFont| {
            let r = CGRect::new(CGPoint::new(MARGIN, top), CGSize::new(wide, bounds.size.height));
            write(text, r, font, &NSColor::labelColor());
        };
        text(heading, MARGIN, &head());
        text(words, *below, &plain());
        let buttons = buttons.borrow();
        let ready = buttons.ready(clock::now());
        for (n, (_, name, r)) in buttons.all.iter().enumerate() {
            let shape = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(*r, 6.0, 6.0);
            NSColor::controlColor().setFill();
            shape.fill();
            let chosen = n == buttons.chosen;
            if chosen { NSColor::keyboardFocusIndicatorColor() } else { NSColor::separatorColor() }
                .setStroke();
            shape.setLineWidth(if chosen { 3.0 } else { 1.0 });
            shape.stroke();
            let size = measure(name, WIDTH, &plain());
            let left = r.origin.x + (r.size.width - size.width) / 2.0;
            let top = r.origin.y + (r.size.height - size.height) / 2.0;
            let color = if ready { NSColor::labelColor() } else { NSColor::disabledControlTextColor() };
            write(name, CGRect::new(CGPoint::new(left, top), size), &plain(), &color);
        }
    }
}

impl Panel {
    /// Whether all of it is there to be read: where it was put, and under nothing.
    fn stands(&self) -> bool {
        self.isVisible() && self.frame() == self.ivars().get() && !covered(self)
    }
}

/// Has a screen reader say it, if one is on.
fn read_out(text: &str) {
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

fn head() -> Retained<NSFont> {
    NSFont::boldSystemFontOfSize(15.0)
}

fn plain() -> Retained<NSFont> {
    NSFont::systemFontOfSize(13.0)
}

fn style(font: &NSFont, color: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
    // SAFETY: names that AppKit defines and never changes.
    let names = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    NSDictionary::from_slices(&names, &[font.as_ref(), color.as_ref()])
}

fn write(text: &str, r: CGRect, font: &NSFont, color: &NSColor) {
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

fn measure(text: &str, wide: CGFloat, font: &NSFont) -> CGSize {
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

fn panel(
    main: MainThreadMarker,
    heading: &str,
    words: &str,
    offered: &[(Pressed, &'static str)],
    shared: &Shared,
) -> Retained<Panel> {
    let wide = WIDTH - 2.0 * MARGIN;
    let below = MARGIN + measure(heading, wide, &head()).height + 10.0;
    let row = below + measure(words, wide, &plain()).height + MARGIN;
    // From the right, as dialogs have them.
    let mut right = WIDTH - MARGIN;
    let mut buttons: Vec<_> = offered
        .iter()
        .rev()
        .map(|(answer, name)| {
            let long = measure(name, WIDTH, &plain()).width + 28.0;
            right -= long;
            let r = CGRect::new(CGPoint::new(right, row), CGSize::new(long, HIGH));
            right -= 10.0;
            (*answer, *name, r)
        })
        .collect();
    buttons.reverse();
    let r = place(main, CGSize::new(WIDTH, row + HIGH + MARGIN));

    let asking = Asking {
        heading: heading.to_owned(),
        words: words.to_owned(),
        below,
        buttons: RefCell::new(Buttons::new(buttons, clock::now())),
        shared: shared.clone(),
    };
    let view = View::alloc(main).set_ivars(asking);
    // SAFETY: a view is made with its place.
    let view: Retained<View> =
        unsafe { msg_send![super(view), initWithFrame: CGRect::new(CGPoint::ZERO, r.size)] };
    // What a screen reader reads out. It offers nothing to press: the keys do that.
    view.setAccessibilityElement(true);
    // SAFETY: a name that AppKit defines and never changes.
    view.setAccessibilityRole(Some(unsafe { NSAccessibilityStaticTextRole }));
    let names = offered.iter().map(|(_, name)| *name).collect::<Vec<_>>().join(", ");
    let all = format!("{heading}\n{words}\nTab goes from one answer to the next, Space gives it: {names}.");
    view.setAccessibilityLabel(Some(&NSString::from_str(&all)));

    let how = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let window = Panel::alloc(main).set_ivars(std::cell::Cell::new(r));
    // SAFETY: a panel is made with these.
    let window: Retained<Panel> = unsafe {
        msg_send![super(window), initWithContentRect: r, styleMask: how,
            backing: NSBackingStoreType::Buffered, defer: false]
    };
    // SAFETY: it is ours for as long as it is kept, so closing it may not let it go.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setLevel(LEVEL);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary,
    );
    window.setHidesOnDeactivate(false);
    window.setMovable(false);
    window.setHasShadow(true);
    window.setTitle(&NSString::from_str(heading));
    window.setContentView(Some(&view));
    window.makeFirstResponder(Some(&view));
    window
}

/// Puts a question up, over everything. It gets the keys, but no app loses the front.
pub(super) fn show(heading: &str, words: &str, offered: &[(Pressed, &'static str)], shared: &Shared) {
    let Some(main) = MainThreadMarker::new() else { return };
    if *crate::lock(&shared.0) != Stand::Waits {
        return;
    }
    let window = panel(main, heading, words, offered, shared);
    window.orderFrontRegardless();
    window.makeKeyWindow();
    NSBeep();
    if let Some(all) = window.contentView().and_then(|v| v.accessibilityLabel()) {
        read_out(&all.to_string());
    }
    clock::trace(&format!("question: up, with the keys: {}", window.isKeyWindow()));
    ASKING.set(Some(window));
    tell(shared, Stand::Up);
}

/// Every now and then: whether it still stands, and whether it can be answered now.
pub(super) fn look() {
    let (Some(main), Some(window)) = (MainThreadMarker::new(), ASKING.with_borrow(Clone::clone)) else {
        return;
    };
    let Some(view) = window.contentView().and_then(|v| v.downcast::<View>().ok()) else { return };
    if !window.isVisible() {
        // Something closed it, and that is a no.
        tell(&view.ivars().shared, Stand::Over(Pressed::Dont));
        return;
    }
    if !window.stands() {
        view.ivars().buttons.borrow_mut().again(clock::now());
        let was = window.ivars().get();
        let r = if on_a_screen(main, &was) { was } else { place(main, was.size) };
        window.ivars().set(r);
        window.setFrame_display(r, true);
        window.orderFrontRegardless();
    }
    view.setNeedsDisplay(true);
}

/// Takes it away.
pub(super) fn close() {
    if let Some(window) = ASKING.take() {
        window.close();
    }
}
