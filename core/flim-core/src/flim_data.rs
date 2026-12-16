// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The one hidden field Flim apps add to Signal messages (decision 021).

use prost::Message;

/// The version of the format of the whole field.
pub const FORMAT_VERSION: u32 = 1;

/// The largest field that is sent or read.
pub const MAX_SIZE: usize = 32 * 1024;

/// Field numbers are never reused. Newer parts are skipped by older apps.
#[derive(Clone, PartialEq, Eq, Message)]
pub struct FlimData {
    #[prost(uint32, tag = "1")]
    pub version: u32,
    /// How to wake the sender for this chat (decision 022).
    #[prost(bytes = "vec", optional, tag = "2")]
    pub doorbell_token: Option<Vec<u8>>,
    /// Sent by itself in answer to another message, and never answered.
    #[prost(bool, tag = "3")]
    pub automatic: bool,
}

impl FlimData {
    pub fn new() -> Self {
        Self {
            version: FORMAT_VERSION,
            ..Self::default()
        }
    }

    /// Reads a field received from someone. Anyone can write their own client,
    /// so a field of the wrong size or shape is ignored. A higher version is
    /// never a reason to ignore it.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_SIZE {
            return None;
        }
        Self::decode(bytes).ok().filter(|data| data.version > 0)
    }
}
