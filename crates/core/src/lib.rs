//! Platform-independent core of Rusticle.
//!
//! No Win32 here: everything in this crate is pure logic that can be unit
//! tested on any OS.

#![forbid(unsafe_code)]

pub mod config;
pub mod presets;
pub mod render;
