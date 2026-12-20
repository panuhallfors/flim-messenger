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
/// How long a recording is, if it is in one of the two formats voice messages
/// come in: an MP4 container, or plain AAC (ADTS).
pub fn audio_seconds(bytes: &[u8]) -> Option<u64> {
    adts_seconds(bytes).or_else(|| mp4_seconds(bytes))
}

/// The contents of the first box of this kind.
fn mp4_box<'a>(mut bytes: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    loop {
        let size = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?);
        let (header, size) = match size {
            0 => (8, bytes.len()),
            1 => {
                let size = u64::from_be_bytes(bytes.get(8..16)?.try_into().ok()?);
                (16, usize::try_from(size).ok()?)
            }
            size => (8, size as usize),
        };
        let found = bytes.get(4..8)? == kind;
        let contents = bytes.get(header..size)?;
        if found {
            return Some(contents);
        }
        bytes = &bytes[size..];
    }
}

fn mp4_seconds(bytes: &[u8]) -> Option<u64> {
    let header = mp4_box(mp4_box(bytes, b"moov")?, b"mvhd")?;
    let number = |at: usize| {
        Some(u64::from(u32::from_be_bytes(
            header.get(at..at + 4)?.try_into().ok()?,
        )))
    };
    let (scale, length) = if *header.first()? == 1 {
        (number(20)?, (number(24)? << 32) | number(28)?)
    } else {
        (number(12)?, number(16)?)
    };
    length.checked_div(scale).filter(|seconds| *seconds > 0)
}

fn adts_seconds(mut bytes: &[u8]) -> Option<u64> {
    const RATES: [u64; 13] = [
        96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025,
        8_000, 7_350,
    ];
    let mut samples = 0;
    let mut rate = None;
    while let Some(head) = bytes.get(..7) {
        if head[0] != 0xFF || head[1] & 0xF6 != 0xF0 {
            break;
        }
        rate = RATES.get(usize::from(head[2] >> 2 & 0xF)).copied();
        samples += 1024 * (u64::from(head[6] & 3) + 1);
        let size =
            usize::from(head[3] & 3) << 11 | usize::from(head[4]) << 3 | usize::from(head[5] >> 5);
        bytes = bytes.get(size.max(7)..).unwrap_or_default();
    }
    Some(samples / rate?)
}

#[cfg(test)]
mod lengths {
    use super::*;

    fn mp4_part(kind: &[u8; 4], contents: &[u8]) -> Vec<u8> {
        let mut part = (contents.len() as u32 + 8).to_be_bytes().to_vec();
        part.extend(kind);
        part.extend(contents);
        part
    }

    #[test]
    fn d027_the_length_of_a_recording_is_read_from_the_recording() {
        let mut header = vec![0; 12];
        header.extend(44_100_u32.to_be_bytes());
        header.extend((44_100_u32 * 1_801).to_be_bytes());
        header.extend([0; 80]);
        let mut file = mp4_part(b"ftyp", b"M4A ");
        file.extend(mp4_part(b"mdat", &[7; 100]));
        file.extend(mp4_part(b"moov", &mp4_part(b"mvhd", &header)));
        assert_eq!(audio_seconds(&file), Some(1_801));
        // Cut short, or not a recording.
        assert_eq!(audio_seconds(&file[..150]), None);
        assert_eq!(audio_seconds(b"sound"), None);
        assert_eq!(audio_seconds(&[0; 64]), None);

        // Plain AAC: 16 kHz, so 125 frames of 1024 samples are 8 seconds.
        let frame = [0xFF, 0xF1, 8 << 2, 0, 1, 2 << 5, 0xFC, 1, 2, 3];
        assert_eq!(audio_seconds(&frame.repeat(125)), Some(8));
    }
}
