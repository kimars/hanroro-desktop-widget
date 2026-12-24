#![recursion_limit = "512"]
#[cfg(windows)]
pub mod app;
pub mod model;
#[cfg(windows)]
pub mod platform;
pub mod protocol;

#[cfg(feature = "original-ui")]
pub mod qt_ui;
