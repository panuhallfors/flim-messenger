// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the app and Flim's own transcription service send each other
//! (decision 027). One HTTPS request makes a brief: the audio, the chat
//! context and the invitation code. The app does not choose models or send
//! prompts.

use serde::{Deserialize, Serialize};

use crate::{Brief, ContextItem, Failure};

/// The longest audio the service takes.
pub const LONGEST_AUDIO_SECONDS: u64 = 30 * 60;

/// Where things are on the service.
pub const CHECK_PATH: &str = "/v1/check";
pub const BRIEF_PATH: &str = "/v1/brief";

/// The part of the request that is not the audio.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefRequest {
    pub context: Vec<ContextItem>,
    /// How long the voice message is, as the app knows it.
    pub duration_seconds: Option<u64>,
}

/// What the service answers when it made a brief.
pub type BriefResponse = Brief;

/// What the service answers when it did not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub failure: Failure,
}

/// Whether a code is known and in use: the answer of the check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CodeState {
    Valid,
    Unknown,
    Revoked,
}
