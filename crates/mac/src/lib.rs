//! The platform interface on the Mac. So far its clock and the front.
#![cfg(target_os = "macos")]

pub mod clock;
pub mod front;
