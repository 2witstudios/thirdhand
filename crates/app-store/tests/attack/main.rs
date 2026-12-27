//! An outsider's attacks on `app-store mcp`. Everything in `holes` and `keeping_holes` was open once and is closed
//! now; what is in `held` couldn't be broken. `again` is the second look: its tests fail
//! as long as what they claim is true. `again_held` is what held then.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, dead_code, unreachable_pub)]

mod again;
mod again_held;
#[path = "../practice/bench.rs"]
mod bench;
mod harness;
mod held;
mod holes;
mod keeping_holes;
#[path = "../practice/made_up.rs"]
mod made_up;
