// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the core and Flim's own transcription service share (decisions 023,
//! 025 and 027): the limits of a title and summary, the failures, calling an
//! OpenAI-compatible service, and the format of what the app and Flim's
//! service send each other. There is no Signal code here, and no logging: the
//! audio, the text and the keys never leave a function except to the address
//! they belong to.

pub mod openai;
pub mod service;
pub mod wire;

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

/// A title is at most this many characters, as the reader sees them: an emoji
/// is one.
pub const TITLE_MAX: usize = 40;
/// A summary is at most this many.
pub const SUMMARY_MAX: usize = 170;

/// Cuts a text to `max` characters, ending with "…" if it was cut.
pub fn cut(text: &str, max: usize) -> String {
    let graphemes: Vec<&str> = text.graphemes(true).collect();
    if graphemes.len() <= max {
        return text.to_owned();
    }
    let mut cut: String = graphemes[..max.saturating_sub(1)].concat();
    cut.push('…');
    cut
}

/// What a method gives back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    pub title: String,
    pub summary: String,
    pub transcript: String,
}

impl Brief {
    /// With the hard limits applied, wherever the texts are shown.
    pub fn limited(self) -> Self {
        Self {
            title: cut(self.title.trim(), TITLE_MAX),
            summary: cut(self.summary.trim(), SUMMARY_MAX),
            transcript: self.transcript,
        }
    }
}

/// Why no brief was made. The app turns each into plain words (decision 023).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    General,
    /// The audio is too long for the service.
    TooLong,
    NoMethod,
    NoAnswer,
    ServiceFault,
    AllowanceUsedUp,
    TooManyRequests,
    SignInRefused,
    WrongSettings,
    UnusableAnswer,
}

/// One message of the chat, as text: sender and what it says, or its kind
/// (decision 023).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextItem {
    /// Set on the message that the voice message replies to.
    pub reply_target: bool,
    pub sender: String,
    pub text: String,
}

/// The audio of a voice message.
#[derive(Clone)]
pub struct Audio {
    pub bytes: Vec<u8>,
    pub content_type: String,
}
