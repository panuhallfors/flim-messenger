// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Cortecs, the router that sends the audio and the text on to providers in the
//! EU that keep nothing (decision 027).

use async_trait::async_trait;
use flim_brief::{Audio, Brief, ContextItem, Failure, openai};

use crate::api::Maker;

pub const ADDRESS: &str = "https://api.cortecs.ai/v1";
pub const TRANSCRIPTION_MODEL: &str = "faster-whisper-large-v3";
pub const SUMMARY_MODEL: &str = "ministral-8b:latest";

/// What the summary model is told by Flim's own service (decision 027). It is
/// its own text, so that tuning it for this model never changes what custom
/// servers get (decision 025). It starts as the same words.
///
/// This is the prompt for Flim's own service. Custom servers have a similar
/// prompt, `CUSTOM_SERVER_SYSTEM_MESSAGE` in `core/flim-brief/src/openai.rs`.
/// When one is updated, consider whether the other needs the same change.
pub const SYSTEM_MESSAGE: &str = "Below is a transcription of a voice message from a person to another person, with optional surrounding chat context. Please create a title (maximum four words, maximum 35 characters), and a short summary (the summary should be maximum four short sentences, and maximum 20 words, and maximum 160 characters) about what is covered in the message. Write both the title and the summary in the same language as the voice message transcript. Use the same tone of voice as the sender has in the original voice message; if the original message is informal, then also write informally. Do not refer to who is the one sending the message (example: instead of saying 'The speaker likes roses', just write 'I like roses'). Only capitalize the first letter of the title (apart from names of course). If you cannot find the title, just write an empty string. If you cannot find the summary, just write an empty string. Use the chat context only to place what was said; do not invent spoken words that are not in the transcript. Reply with only a JSON object with string fields \"title\" and \"summary\", and nothing else.";

pub struct Cortecs {
    settings: openai::Settings,
}

impl Cortecs {
    /// `key` is Flim's own key at Cortecs, and `address` is where Cortecs is.
    pub fn new(address: &str, key: &str) -> Self {
        let extra = serde_json::json!({
            "preference": "speed",
            "eu_native": true,
            "allow_zero_data_retention": true,
        });
        Self {
            settings: openai::Settings {
                transcription_address: address.to_owned(),
                transcription_key: key.to_owned(),
                transcription_model: TRANSCRIPTION_MODEL.to_owned(),
                summary_address: address.to_owned(),
                summary_key: key.to_owned(),
                summary_model: SUMMARY_MODEL.to_owned(),
                summary_extra: extra.as_object().cloned(),
                system_message: SYSTEM_MESSAGE.to_owned(),
            },
        }
    }
}

#[async_trait]
impl Maker for Cortecs {
    async fn make(&self, audio: &Audio, context: &[ContextItem]) -> Result<Brief, Failure> {
        openai::make(&self.settings, audio, context).await
    }
}
