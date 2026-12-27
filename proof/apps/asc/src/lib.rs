//! A practice copy of App Store Connect, written from Apple's documentation: its API, which the tool `app-store`
//! talks to, and the pages that a person or thirdhand works on. Both show and change one store.
// It is only ever used by tests, and a wrong step in one should stop it at once.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod api;
pub mod server;
pub mod site;
