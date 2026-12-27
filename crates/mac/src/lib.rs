//! The platform interface on the Mac. So far only its clock: how it reads waits for HAND-1.2.
#![cfg(target_os = "macos")]

pub mod clock;
