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
    /// On a voice message: a title and summary from the sender may follow
    /// (decision 023).
    #[prost(bool, tag = "4")]
    pub brief_expected: bool,
    /// The summary of one voice message is not coming after all.
    #[prost(message, optional, tag = "5")]
    pub no_brief: Option<NoBrief>,
    /// Title, summary and transcript of one voice message.
    #[prost(message, optional, tag = "6")]
    pub brief: Option<BriefData>,
}

/// A voice message is named by its sender and its time. The sender is the one
/// who carries this field.
#[derive(Clone, PartialEq, Eq, Message)]
pub struct NoBrief {
    #[prost(uint64, tag = "1")]
    pub target: u64,
}

#[derive(Clone, PartialEq, Eq, Message)]
pub struct BriefData {
    #[prost(uint64, tag = "1")]
    pub target: u64,
    #[prost(string, tag = "2")]
    pub title: String,
    #[prost(string, tag = "3")]
    pub summary: String,
    #[prost(string, tag = "4")]
    pub transcript: String,
}

/// The room that the rest of a field may take, besides the brief.
const OTHER_PARTS: usize = 512;

impl BriefData {
    /// Shortens the transcript from the end, with "…", so that the field stays
    /// within what decision 021 allows. The sender keeps the full text.
    pub fn fitted(mut self) -> Self {
        let mut data = FlimData::new();
        data.brief = Some(self.clone());
        let room = MAX_SIZE.saturating_sub(OTHER_PARTS);
        let size = data.encoded_len();
        if size <= room {
            return self;
        }
        let mut keep = self.transcript.len().saturating_sub(size - room + 3);
        while !self.transcript.is_char_boundary(keep) {
            keep -= 1;
        }
        self.transcript.truncate(keep);
        self.transcript.push('…');
        self
    }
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
