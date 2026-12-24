#![recursion_limit = "512"]
pub mod model;
#[cfg(windows)]
pub mod platform;
pub mod protocol;

#[cfg(feature = "original-ui")]
pub mod qt_ui;

#[cfg(windows)]
pub mod installation;
