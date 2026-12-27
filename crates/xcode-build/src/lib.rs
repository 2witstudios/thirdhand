//! Builds an app with Xcode for the store, and keeps the package where an upload finds it. It knows no brief, asks
//! nobody and talks to no one at Apple: what to build, and with which key, whoever calls it says. So it depends on
//! none of our other crates, and `rules` fails when it does.

pub mod build;
pub mod file;
mod keyfile;
pub mod programs;
pub mod project;
mod signing;
pub mod trouble;
