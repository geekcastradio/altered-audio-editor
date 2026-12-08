// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! The native Waveform surface.
//!
//! This is its own small crate because putting a child window under the main
//! window needs one `unsafe` call, and the app crate forbids `unsafe`
//! everywhere. The crate knows nothing about peaks or the page: the app hands
//! it a function that builds the waveform columns, and functions that run
//! script in the page and give the page the keyboard back.
//!
//! Windows only. Elsewhere `AVAILABLE` is false and nothing else exists.

/// True where this build has a native surface.
pub const AVAILABLE: bool = cfg!(windows);

#[cfg(windows)]
mod surface;
#[cfg(windows)]
pub use surface::{start, ColumnBuilder, ColumnRequest, Host, Proxy, Scene};
