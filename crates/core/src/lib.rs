//! Platform-independent core of Rusticle.
//!
//! No Win32 here: everything in this crate is pure logic that can be unit
//! tested on any OS. Modules (config, presets, render, sharecode, switcher)
//! are added from Phase 2 on.

#![forbid(unsafe_code)]
