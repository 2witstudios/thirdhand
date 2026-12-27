//! An outsider's attacks on `app-store mcp`. Everything in `holes` and `keeping_holes` was open once and is closed
//! now; what is in `held` couldn't be broken.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, dead_code, unreachable_pub)]

#[path = "../practice/bench.rs"]
mod bench;
mod harness;
mod held;
mod holes;
mod keeping_holes;
#[path = "../practice/made_up.rs"]
mod made_up;
