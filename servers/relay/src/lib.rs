// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The push relay (decision 022). It stores where to send a push and the
//! hashes of the tokens that ring it, and nothing about who rang whom, or when.
//! It never connects to Signal and sends nothing on its own initiative.

pub mod api;
pub mod limits;
pub mod push;
pub mod store;

pub use api::{Relay, router};
