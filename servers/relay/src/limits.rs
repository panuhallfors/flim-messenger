// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! How often a token or a source may ring. In memory only: restarting forgets
//! it, and it is never written anywhere.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct Limits {
    window: Duration,
    per_token: usize,
    per_source: usize,
    seen: Mutex<Seen>,
}

#[derive(Default)]
struct Seen {
    tokens: HashMap<Vec<u8>, Vec<Instant>>,
    sources: HashMap<String, Vec<Instant>>,
}

impl Limits {
    pub fn new(window: Duration, per_token: usize, per_source: usize) -> Self {
        Self {
            window,
            per_token,
            per_source,
            seen: Mutex::default(),
        }
    }

    /// What the service uses: 10 rings a minute for a token, 120 for a source.
    pub fn standard() -> Self {
        Self::new(Duration::from_secs(60), 10, 120)
    }

    /// Whether a ring may go on. The attempt counts, so asking over and over
    /// does not help.
    pub fn allow(&self, token: &[u8], source: &str, now: Instant) -> bool {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let window = self.window;
        let within = |times: &mut Vec<Instant>, most: usize| {
            times.retain(|at| now.duration_since(*at) < window);
            times.push(now);
            times.len() <= most
        };
        let token_ok = within(
            seen.tokens.entry(token.to_vec()).or_default(),
            self.per_token,
        );
        let source_ok = within(
            seen.sources.entry(source.to_owned()).or_default(),
            self.per_source,
        );
        // Forget what has gone quiet, so the memory does not grow.
        if seen.tokens.len() > 10_000 {
            seen.tokens
                .retain(|_, times| times.iter().any(|at| now.duration_since(*at) < window));
        }
        if seen.sources.len() > 10_000 {
            seen.sources
                .retain(|_, times| times.iter().any(|at| now.duration_since(*at) < window));
        }
        token_ok && source_ok
    }
}
