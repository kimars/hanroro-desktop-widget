#![recursion_limit = "512"]
#[cfg(windows)]
pub mod app;
pub mod model;
#[cfg(windows)]
pub mod platform;
pub mod protocol;
