// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Flim's transcription service (decision 027): makes the title, summary and
//! transcript of a voice message. It keeps the hashes of invitation codes and
//! nothing about a brief: no audio, no text, no log of requests.

pub mod api;
pub mod cortecs;
pub mod limits;
pub mod store;

pub use api::{Service, router};
