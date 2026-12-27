//! An outsider's attacks on `app-store mcp`. Everything in `holes`, `keeping_holes`, `again` and `third` was open once
//! and is closed now, `everywhere` tries the same rules elsewhere, and `fourth` was the last look. What is in `held`,
//! `again_held` and `third_held` couldn't be broken. Each was seen to fail once with its protection taken out.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, dead_code, unreachable_pub)]

mod again;
mod again_held;
#[path = "../practice/bench.rs"]
mod bench;
mod everywhere;
mod fourth;
mod harness;
mod held;
mod holes;
mod keeping_holes;
#[path = "../practice/made_up.rs"]
mod made_up;
mod third;
mod third_held;
