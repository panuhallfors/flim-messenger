// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The shared core of Flim (decision 002): everything that is not user interface.

pub mod account;
pub mod attachments;
pub mod blocking;
pub mod chats;
pub mod client;
pub mod contacts;
pub mod conversation;
pub mod db;
mod error;
mod ffi;
pub mod flim_data;
pub mod group_state;
pub mod groups;
pub mod link;
pub mod link_preview;
pub mod lock;
pub mod messages;
pub mod protocol;
pub mod receive;
pub mod safety;
pub mod send;
pub mod timeline;
pub mod updates;

pub use error::{Error, Problem, Result};

uniffi::setup_scaffolding!();

/// The client name sent to Signal (decision 003).
pub const USER_AGENT: &str = concat!(
    "Flim/",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("FLIM_PLATFORM"),
    ")"
);

#[cfg(test)]
mod tests;
