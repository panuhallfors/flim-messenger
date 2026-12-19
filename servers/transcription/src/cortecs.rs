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
