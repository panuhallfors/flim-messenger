// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! How often one source may ask. In memory only: restarting forgets it, and a
//! source address is never written anywhere (decision 027).

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct Limits {
    window: Duration,
    most: usize,
    seen: Mutex<HashMap<String, Vec<Instant>>>,
}

impl Limits {
    pub fn new(window: Duration, most: usize) -> Self {
        Self {
            window,
            most,
            seen: Mutex::default(),
        }
    }

    /// 20 requests a minute from one source.
    pub fn standard() -> Self {
        Self::new(Duration::from_secs(60), 20)
    }

    /// Whether this request may go on. The attempt counts.
    pub fn allow(&self, source: &str, now: Instant) -> bool {
        let mut seen = self.seen.lock().unwrap_or_else(|p| p.into_inner());
        let window = self.window;
        let times = seen.entry(source.to_owned()).or_default();
        times.retain(|at| now.duration_since(*at) < window);
        times.push(now);
        let allowed = times.len() <= self.most;
        if seen.len() > 10_000 {
            seen.retain(|_, times| times.iter().any(|at| now.duration_since(*at) < window));
        }
        allowed
    }
}
