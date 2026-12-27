//! An outsider's attacks on `app-store mcp`. `holes` and `keeping_holes` fail as long as what they claim is true; `held` passes, because
//! these defences couldn't be broken.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, dead_code, unreachable_pub)]

#[path = "../practice/bench.rs"]
mod bench;
mod harness;
mod held;
mod holes;
mod keeping_holes;
