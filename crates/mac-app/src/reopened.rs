//! Hearing that somebody opened the app while its process runs already.

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSApplicationDelegate};
use objc2_foundation::{NSObject, NSObjectProtocol};

struct Then(Box<dyn Fn()>);

define_class!(
    // SAFETY: NSObject asks nothing of what is made from it, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Then]
    struct Hears;

    // SAFETY: it asks nothing more.
    unsafe impl NSObjectProtocol for Hears {}

    // SAFETY: the method is as Apple describes it.
    unsafe impl NSApplicationDelegate for Hears {
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _: &NSApplication, _: bool) -> bool {
            self.ivars().0();
            // There is nothing that macOS should show.
            false
        }
    }
);

/// Does this on the main thread each time, for as long as the process lives. Being started isn't one.
pub fn hear(main: MainThreadMarker, then: impl Fn() + 'static) {
    let hears = Hears::alloc(main).set_ivars(Then(Box::new(then)));
    // SAFETY: `init` of NSObject, which takes nothing.
    let hears: Retained<Hears> = unsafe { msg_send![super(hears), init] };
    NSApplication::sharedApplication(main).setDelegate(Some(ProtocolObject::from_ref(&*hears)));
    // The application doesn't keep it.
    std::mem::forget(hears);
}
