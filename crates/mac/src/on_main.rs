//! What only the main thread may do or know. It is always busy with macOS's reports, so nothing slow may go there.

use std::sync::mpsc::channel;
use std::time::Duration;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_foundation::NSOperationQueue;

/// Has it do something. These are done in the order they are asked for.
pub(crate) fn tell(what: impl Fn() + Send + 'static) {
    // SAFETY: the block owns all it has, and all of that may be used from any thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&RcBlock::new(what)) };
}

/// Has it look something up. Nothing if it is too busy for that.
pub(crate) fn ask<T: Send + 'static>(what: impl Fn() -> T + Send + 'static, patience: Duration) -> Option<T> {
    if MainThreadMarker::new().is_some() {
        return Some(what());
    }
    let (say, said) = channel();
    tell(move || drop(say.send(what())));
    said.recv_timeout(patience).ok()
}
