//! Every wait that isn't for an event, and every way round something macOS does, each with its reason.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::time::Duration;

use engine::hands::Moment;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use objc2_core_graphics::CGSessionCopyCurrentDictionary;

/// How long to wait for the main thread to give the list of apps. It answers at once unless it is busy, and
/// nothing slow may run there; the front was reported 1 s late when something did (`docs/mac.md`).
pub(crate) const MAIN_THREAD: Duration = Duration::from_millis(250);

/// For how long the words we wrote may take to show in their field. The engine waits
/// 1 s for what proves a step.
pub(crate) const COMES_OF_IT: Duration = Duration::from_secs(2);

/// How long to wait for the main thread to say who is in front, as the front is asked back a second time. The person is
/// waiting for it, and there is another way to ask that needs no answer first.
pub(crate) const WHO_IS_IN_FRONT: Duration = Duration::from_millis(50);

/// The longest that the call made on purpose waits for an app. The answer isn't needed, only that macOS sees the call.
pub(crate) const KNOCK: Duration = Duration::from_millis(500);

/// When a read has to be over inside, so that it is over in time outside. macOS is told how long each question may take
/// and goes over that: an app that hung was given 250 ms, and the read took 350.2 (macOS 15, run 52125777032).
pub(crate) fn sooner(until: Moment) -> Moment {
    const EARLIER: Duration = Duration::from_millis(20);
    Moment(until.0.saturating_sub(EARLIER))
}

/// How long an app may still take to answer a press once a window has opened. A button that opens an alert
/// answers only when that is closed; one that opens a window answers a moment after.
pub(crate) const DIALOG: Duration = Duration::from_millis(100);

/// For how long macOS keeps what an app said of its menus. The first question about one makes a copy, even if it is
/// only for a title, and that is all anyone hears for 1.0 s: that Save is disabled although the app came forward
/// since, or enabled although it went back (runs 52084056373 and 52084822378).
pub(crate) const MENU_KEPT: Duration = Duration::from_millis(1100);

/// How long a menu's items are remembered for one who asks again before the app has come forward. The engine
/// waits 10 s at most for the person's hands to be still, and as long for another agent to be done.
pub(crate) const MENU_KNOWN: Duration = Duration::from_secs(25);

/// How much later than an app's list takes the keyboard it can be seen among the windows [guess]. On another desktop than the person's
/// they chose in it within some 60 ms, and it was seen only after that (macOS 26, run 52279385504).
pub(crate) const MENU_NAMED: Duration = Duration::from_millis(100);

/// Whether this display is off. A plain function of the system's that the bindings leave out.
pub(crate) fn is_asleep(display: u32) -> bool {
    unsafe extern "C" {
        fn CGDisplayIsAsleep(display: u32) -> u32;
    }
    // SAFETY: a number goes in and one comes out.
    unsafe { CGDisplayIsAsleep(display) != 0 }
}

/// How much of a window has to be seen, each way, for its page to count as drawn [guess]: macOS doesn't say when it calls one covered, and
/// the rounded corners of a window over it leave a little.
pub(crate) const A_PIECE: f64 = 20.0;

/// How long an open menu gets to shut after it was told to, before Escape is tried [guess]. Chrome's take no word but the
/// key (measured by the proof lane, runs 52070513944 and 52072326259).
pub(crate) const MENU_CLOSES: Duration = Duration::from_millis(400);

/// How long after macOS has said that an app has finished starting we can hear that it comes forward by that. Chrome with a
/// used profile came 0.41 s after, and we heard of it only 0.78 s after (macOS 15, run 52172861270). This is twice that [guess].
pub(crate) const COMES_AGAIN: Duration = Duration::from_millis(1500);

/// How often the windows are looked at while an app is being started. Nothing says when its first one is on the screen: as
/// macOS said that the app had finished, it wasn't yet (macOS 15 and 26, run 52181220417).
pub(crate) const LOOKS_AGAIN: Duration = Duration::from_millis(100);

/// How long a list may be on the screen: it has the person's keyboard then. It was read within 69 ms in AppKit and 92 in SwiftUI
/// (macOS 15 and 26, run 52206955920), and was shut some 30 ms after it was told to (run 52164472338).
pub(crate) const LIST_STANDS: Duration = Duration::from_millis(200);
/// How long an app gets for one question about a list that isn't on the screen yet [guess].
pub(crate) const ASKS: Duration = Duration::from_millis(50);
/// For how long a key is looked out for that macOS counts late. Of 400 on macOS 26 two were counted 36 and 113 ms after they were sent
/// (runs 52217048063 and 52212610875). The first of them macOS took in that late as well; of the other that isn't known. This is four
/// times the longer one [guess].
pub(crate) const KEY_COUNTS: Duration = Duration::from_millis(500);
/// For how long one that didn't come by then is looked out for, so that it doesn't stay over the person's work [guess].
pub(crate) const LIST_LATE: Duration = Duration::from_secs(10);

/// How long a browser that was just asked for its pages may take to bring them. Usually 2.3 s; one just started on
/// a slow machine took more than 4 (`FINDINGS.md`). Until then its page counts as loading.
pub(crate) const PAGES: Duration = Duration::from_secs(10);
/// The window for files comes this long after its button was pressed at the latest: for a browser's first one macOS starts a
/// service, on which the browser waits. 8.6 s in Chrome on a hosted Mac, and longer in Safari (run 52308531469).
pub(crate) const FILES: Duration = Duration::from_secs(20);

/// How late macOS counts what the person does with the mouse: about every half second (`FINDINGS.md`).
pub(crate) const COUNTS_LATE: Duration = Duration::from_millis(600);

/// How long after asking for pages without getting any to ask again. Chrome begins about 2 s after it was asked, and
/// [guess] being asked meanwhile starts that anew. One that was only just starting had none after 20 s (run
/// 52076642811).
pub(crate) const ASK_AGAIN: Duration = Duration::from_secs(4);

/// How long an app may take to hear that thirdhand is done with it. Nothing waits for an answer.
pub(crate) const LAST_WORD: Duration = Duration::from_millis(100);

/// How long one app may take to raise one of its windows, and all of them together. Each does it when it gets to it,
/// 10 to 60 ms in the proof lane's runs, but a Finder that has just opened a window took more than 150 ms to say
/// which windows it has (run 52086572541), and once more than 500 ms (run 52096187260). So all are tried twice.
pub(crate) const RAISING: Duration = Duration::from_millis(500);
/// See [`RAISING`].
pub(crate) const PUTTING_BACK: Duration = Duration::from_secs(2);
/// How long the order of the windows has to stay before it counts. The proof lane saw it right, and wrong a moment
/// later, when an app got to a raise late (run 52102307195). How long that takes at most isn't known.
pub(crate) const SETTLED: Duration = Duration::from_millis(100);

/// How often to look at what nothing announces: whether a menu is gone from the screen, and, while a list is open,
/// whether the pointer moves.
pub(crate) const WINDOW_SERVER: Duration = Duration::from_millis(5);

/// How long a page may take to bring something into view and to say that it is there [guess].
pub(crate) const SCROLLS: Duration = Duration::from_millis(500);
/// How long Chrome gets to look what lies somewhere, once it was asked [guess].
pub(crate) const LOOKS_THERE: Duration = Duration::from_millis(20);
/// How long the front may be waited for after something was made ready to be clicked. The engine gives up before.
pub(crate) const AIMED: Duration = Duration::from_secs(15);
/// The person's hands have to be still for so long before a click. The engine waits for more before it lends the front.
pub(crate) const PAUSED: Duration = Duration::from_millis(900);
/// How long after each part of a click. With this the pointer was put back 360 of 360 times, and with none at all 81 of 180
/// (macOS 15 and 26, run 52191578498).
pub(crate) const CLICKS: Duration = Duration::from_millis(15);
/// How many things a page may have inside one control.
pub(crate) const DEEP: usize = 30;

/// For how long that one looks out for a list that was asked for just before we ended [guess]. The latest came 697 ms after the press
/// (run 52206955920).
pub(crate) const HELPER_LOOKS: Duration = Duration::from_secs(1);
/// How long after a click in the Dock that no running app takes somebody may still come forward by it, before the person's app is asked for
/// [guess].
pub(crate) const NOBODY_COMES: Duration = Duration::from_millis(1500);
/// How long our own second process may take to say that it knows of a list. It only reads a line.
pub(crate) const HELPER: Duration = Duration::from_millis(250);

/// Brings an app forward without any of its windows, by the window server's own call. False if there is no
/// such call or it says no; whether the app came is for the report to say.
///
/// Only for giving the front back when `activate` didn't: on macOS 27.2 that was seen to do nothing for a Finder
/// without a window (<https://github.com/clintcan/macrdp/pull/382>). On 26 both work, 10 of 10 (run
/// 52054247279). The call is Apple's own and not documented, so it is looked up each time thirdhand starts, and
/// done without if it is gone.
pub fn bring_without_windows(run: u64) -> bool {
    /// How the system numbered processes before they had the numbers we know.
    #[repr(C)]
    #[derive(Default)]
    struct Serial(u32, u32);
    type SetFront = unsafe extern "C" fn(*mut Serial, u32, u32) -> i32;
    type SerialOf = unsafe extern "C" fn(i32, *mut Serial) -> i32;
    /// "No windows", as CoreProcess calls it.
    const NO_WINDOWS: u32 = 0x400;

    static CALLS: OnceLock<Option<(SetFront, SerialOf)>> = OnceLock::new();
    let calls = CALLS.get_or_init(|| {
        let set = symbol(
            c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight",
            c"_SLPSSetFrontProcessWithOptions",
        )?;
        let of = symbol(ACCESSIBILITY, c"GetProcessForPID")?;
        // SAFETY: these are the shapes the two have had since before macOS 10.9. The first takes a process, a
        // window or 0, and options; the second a process number and where to write.
        Some(unsafe {
            (
                std::mem::transmute::<NonNull<c_void>, SetFront>(set),
                std::mem::transmute::<NonNull<c_void>, SerialOf>(of),
            )
        })
    });
    let (Some((set, of)), Ok(pid)) = (calls, i32::try_from(run)) else { return false };
    let mut serial = Serial::default();
    // SAFETY: both get a place of ours that outlives the call.
    unsafe { of(pid, &raw mut serial) == 0 && set(&raw mut serial, 0, NO_WINDOWS) == 0 }
}

/// Asks something in a window for these of itself and of all that is in it, in one question. Gives what each
/// said, or nothing if there is no such call or it says no: then each is asked by itself.
///
/// SwiftUI builds a row that is out of view anew for every question about it, 1 to 2 ms each. This way it does
/// so once: the 60 rows of a window were read in 0.24 and 0.23 s and not in 0.62 and 0.75 (macOS 15 and 26, run
/// 52059491608). A page in Chrome took 6 and 4 ms and not 10 and 8 (run 52065890289). It can't be ended halfway: its
/// own limits on depth and length did nothing, so it is only for what is known to be small.
///
/// The call is Apple's own and in no header, though its libraries list it.
pub(crate) fn whole(el: &AXUIElement, names: &CFArray) -> Option<CFRetained<CFDictionary<CFType, CFType>>> {
    type CopyHierarchy = unsafe extern "C" fn(
        *const AXUIElement,
        *const CFArray,
        *const CFDictionary,
        *mut *mut CFType,
    ) -> i32;
    struct Call(CopyHierarchy, &'static CFString);
    // SAFETY: code and a constant string, which nobody changes.
    unsafe impl Send for Call {}
    // SAFETY: the same.
    unsafe impl Sync for Call {}
    const LIBRARY: &CStr = ACCESSIBILITY;
    static CALL: OnceLock<Option<Call>> = OnceLock::new();
    let Call(call, why) = CALL
        .get_or_init(|| {
            let found = symbol(LIBRARY, c"AXUIElementCopyHierarchy")?;
            let why = symbol(LIBRARY, c"kAXUIElementCopyHierarchyReturnAttributeErrorsKey")?;
            // SAFETY: its own code, on macOS 27.2, takes an element, names, options or nothing, and where to write. The
            // other is a constant that points to a string, for as long as the process lives.
            Some(unsafe {
                Call(
                    std::mem::transmute::<NonNull<c_void>, CopyHierarchy>(found),
                    why.cast::<Option<&'static CFString>>().read()?,
                )
            })
        })
        .as_ref()?;
    // What couldn't be said comes with the reason.
    let options = CFDictionary::<CFString, CFBoolean>::from_slices(&[why], &[CFBoolean::new(true)]);
    let mut out = std::ptr::null_mut();
    // SAFETY: what goes in lives as long as the call, and `out` is ours.
    let error = unsafe { call(el, names, options.as_opaque(), &raw mut out) };
    // SAFETY: what it gives belongs to us, and is let go of in the end.
    let given = NonNull::new(out).map(|p| unsafe { CFRetained::from_raw(p) })?;
    let given = given.downcast::<CFDictionary>().ok().filter(|_| error == 0)?;
    // SAFETY: Accessibility gives CF objects only, and each is looked at before it is used.
    Some(unsafe { CFRetained::cast_unchecked(given) })
}

/// Whether the screen is locked, as this session says. If it says nothing at all, it is taken to be. Who is in front
/// doesn't tell: macOS 15 names the login window also when the app in front has ended, and macOS 26 names it 0.8 s after
/// the session has said that it is locked (run 52172868782).
pub(crate) fn locked() -> bool {
    let said = CGSessionCopyCurrentDictionary();
    // SAFETY: its documentation says that the keys are strings, and the value is looked at before it is used.
    said.is_none_or(|said| locked_by(&*unsafe { CFRetained::cast_unchecked(said) }))
}

/// The same by what the session said. Apple doesn't document this name. It is there only while the screen is locked.
fn locked_by(said: &CFDictionary<CFString, CFType>) -> bool {
    said.get(&CFString::from_static_str("CGSSessionScreenIsLocked")).is_some_and(|is| {
        let no = is.downcast_ref::<CFBoolean>().map(|is| !is.as_bool());
        no.or_else(|| Some(is.downcast_ref::<CFNumber>()?.as_i64()? == 0)) != Some(true)
    })
}

/// Held with a key, by Carbon's bits.
pub(crate) const CMD: u32 = 1;
pub(crate) const CTRL: u32 = 16;

/// What each key of the keyboard in use writes: with cmd, ctrl or 0 held, with shift or not, and by the key's number. Only the main
/// thread may ask. No framework we use has these calls, so they are named here; all are documented by Apple
/// or in its headers.
pub(crate) fn layout() -> BTreeMap<(u32, bool, u16), char> {
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: *const CFString;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut CFType;
        fn TISGetInputSourceProperty(source: *const CFType, key: *const CFString) -> *const CFData;
        fn LMGetKbdType() -> u8;
        #[allow(clippy::too_many_arguments)]
        fn UCKeyTranslate(
            layout: *const u8,
            key: u16,
            action: u16,
            held: u32,
            keyboard: u32,
            options: u32,
            dead: *mut u32,
            most: usize,
            written: *mut usize,
            text: *mut u16,
        ) -> i32;
    }
    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;
    const SHIFT: u32 = 2;

    let mut keys = BTreeMap::new();
    // SAFETY: takes nothing, and what it gives belongs to us.
    let source =
        unsafe { NonNull::new(TISCopyCurrentKeyboardLayoutInputSource()).map(|s| CFRetained::from_raw(s)) };
    let Some(source) = source else { return keys };
    // SAFETY: a source and a name of macOS's own. The layout lives as long as the source.
    let layout =
        unsafe { TISGetInputSourceProperty(&raw const *source, kTISPropertyUnicodeKeyLayoutData).as_ref() };
    // Some have none, such as those for Chinese; their letters are written and not pressed.
    let Some(layout) = layout else { return keys };
    for held in [0, CMD, CTRL].into_iter().flat_map(|held| [held, held | SHIFT]) {
        // Above these are the keypad and the keys with names.
        for key in 0..=50_u16 {
            let (mut dead, mut written, mut text) = (0, 0, [0_u16; 4]);
            // SAFETY: a layout that macOS gave, and places of ours with room for four.
            let error = unsafe {
                UCKeyTranslate(
                    layout.byte_ptr(),
                    key,
                    DISPLAY,
                    held,
                    LMGetKbdType().into(),
                    NO_DEAD_KEYS,
                    &raw mut dead,
                    text.len(),
                    &raw mut written,
                    text.as_mut_ptr(),
                )
            };
            if let (0, 1, Some(Ok(letter))) = (error, written, char::decode_utf16(text).next()) {
                keys.insert((held & !SHIFT, held & SHIFT != 0, key), letter);
            }
        }
    }
    keys
}

/// The window server's number of an app's window, if it can be had. The call is in no header; without it the
/// person's windows stay in the order in which giving the front back leaves them.
pub(crate) fn window_number(el: &AXUIElement) -> Option<i64> {
    type GetWindow = unsafe extern "C" fn(*const AXUIElement, *mut u32) -> i32;
    static CALL: OnceLock<Option<GetWindow>> = OnceLock::new();
    let call = CALL.get_or_init(|| {
        let found = symbol(ACCESSIBILITY, c"_AXUIElementGetWindow")?;
        // SAFETY: it takes an element and where to write the number, as every window manager for the Mac uses it.
        Some(unsafe { std::mem::transmute::<NonNull<c_void>, GetWindow>(found) })
    });
    let mut number = 0;
    // SAFETY: the element lives as long as the call, and the place is ours.
    let error = unsafe { (*call)?(el, &raw mut number) };
    (error == 0).then_some(number.into())
}

/// The library that Accessibility is in.
pub(crate) const ACCESSIBILITY: &CStr =
    c"/System/Library/Frameworks/ApplicationServices.framework/ApplicationServices";

/// Looks up a call or a constant by its name, in a library that is there on every Mac.
pub(crate) fn symbol(library: &CStr, name: &CStr) -> Option<NonNull<c_void>> {
    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const LAZY: c_int = 1;
    // SAFETY: both names end in a zero, and a library that wasn't found isn't asked.
    unsafe {
        let library = dlopen(library.as_ptr(), LAZY);
        if library.is_null() { None } else { NonNull::new(dlsym(library, name.as_ptr())) }
    }
}

/// Whether a pop-up on a page is the browser's own list, by whether it says that it has a pop-up and whether it can be told to
/// expand. WebKit tells nothing inside its own. Only those can be told to expand, whatever the page calls them, and every
/// page's button says that it has one (run 52603834763). What can't be told from the browser's own counts as one.
pub(crate) fn browsers_own(says: Option<bool>, expands: bool) -> bool {
    expands || says != Some(true)
}

#[cfg(test)]
#[path = "../tests/unit/quirks.rs"]
mod tests;
