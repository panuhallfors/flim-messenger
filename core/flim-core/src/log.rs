// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The log file the user can save and send when something goes wrong
//! (decision 019). The core never logs messages, names, numbers, keys, tokens
//! or push addresses (decision 002), and a test reads the source to see that
//! it does not. The log covers the last few days and stays on the phone until
//! the user shares it.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

use tracing::level_filters::LevelFilter;
use tracing_subscriber::{filter::Targets, fmt::MakeWriter, layer::SubscriberExt};

use crate::Result;

/// How many days the log goes back.
pub const KEPT_DAYS: u64 = 3;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// The most the log holds, whatever it says, so that it fits in a message.
const MOST_BYTES: u64 = 2 * 1024 * 1024;

fn folder(directory: &Path) -> PathBuf {
    directory.join("logs")
}

fn file_of_day(directory: &Path, day: u64) -> PathBuf {
    folder(directory).join(format!("day-{day}.log"))
}

fn today() -> u64 {
    crate::messages::now() / DAY_MS
}

/// Removes what is older than the log covers.
fn prune(directory: &Path, today: u64) {
    let Ok(entries) = fs::read_dir(folder(directory)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let day = name
            .strip_prefix("day-")
            .and_then(|rest| rest.strip_suffix(".log"))
            .and_then(|day| day.parse::<u64>().ok());
        if day.is_none_or(|day| day + KEPT_DAYS <= today) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[derive(Clone)]
struct Writer {
    directory: PathBuf,
}

impl<'a> MakeWriter<'a> for Writer {
    type Writer = Box<dyn Write>;

    fn make_writer(&'a self) -> Self::Writer {
        let path = file_of_day(&self.directory, today());
        let too_big = fs::metadata(&path).is_ok_and(|meta| meta.len() > MOST_BYTES);
        match (
            too_big,
            OpenOptions::new().create(true).append(true).open(path),
        ) {
            (false, Ok(file)) => Box::new(file),
            _ => Box::new(io::sink()),
        }
    }
}

/// Only the core's own lines go to the file: the libraries log full account
/// identifiers, which must not be in it (decision 002).
pub(crate) fn own_lines() -> Targets {
    Targets::new().with_target("flim_core", LevelFilter::INFO)
}

static STARTED: OnceLock<()> = OnceLock::new();

/// Starts keeping the log in `directory`. Calling it again does nothing.
pub fn start(directory: &Path) -> Result<()> {
    if STARTED.set(()).is_err() {
        return Ok(());
    }
    fs::create_dir_all(folder(directory))?;
    prune(directory, today());
    let subscriber = tracing_subscriber::fmt()
        .with_writer(Writer {
            directory: directory.to_owned(),
        })
        .with_ansi(false)
        .with_target(true)
        .finish()
        .with(own_lines());
    // Another subscriber may be set already, such as in a test.
    let _ = tracing::subscriber::set_global_default(subscriber);
    Ok(())
}

/// The log as text, the last days, oldest first.
pub fn read(directory: &Path) -> Result<String> {
    prune(directory, today());
    let mut files: Vec<File> = Vec::new();
    let mut days: Vec<u64> = fs::read_dir(folder(directory))
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .strip_prefix("day-")?
                        .strip_suffix(".log")?
                        .parse()
                        .ok()
                })
                .collect()
        })
        .unwrap_or_default();
    days.sort_unstable();
    for day in days {
        files.push(File::open(file_of_day(directory, day))?);
    }
    let mut text = String::new();
    for mut file in files {
        io::Read::read_to_string(&mut file, &mut text).or(Ok::<usize, io::Error>(0))?;
    }
    Ok(text)
}
