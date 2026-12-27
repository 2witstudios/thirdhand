//! An outsider's attacks on `app-store mcp`. Everything in `holes`, `keeping_holes` and `again` was open once and is
//! closed now. What is in `held` and `again_held` couldn't be broken. Each was seen to fail once with its protection
//! taken out.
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
mod third;
mod third_held;
