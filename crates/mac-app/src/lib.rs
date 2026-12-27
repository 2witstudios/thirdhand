//! What thirdhand.app needs of macOS besides the hands: where its things are, being started by launchd, and
//! hearing that it should end.
#![cfg(target_os = "macos")]

pub mod ends;
pub mod introduce;
pub mod loose;
pub mod place;
pub mod signature;
pub mod socket;
