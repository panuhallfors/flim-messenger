// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The log file (decision 019) and what the core never logs (decision 002).

use std::{fs, path::Path};

use crate::{log, messages};

#[test]
fn d019_the_log_covers_the_last_days_and_older_files_go() {
    let directory = tempfile::tempdir().unwrap();
    let logs = directory.path().join("logs");
    fs::create_dir_all(&logs).unwrap();
    let today = messages::now() / (24 * 60 * 60 * 1000);
    fs::write(logs.join(format!("day-{}.log", today - 5)), "too old\n").unwrap();
    fs::write(logs.join(format!("day-{}.log", today - 1)), "yesterday\n").unwrap();
    fs::write(logs.join(format!("day-{today}.log")), "today\n").unwrap();
    fs::write(logs.join("something-else.txt"), "not ours\n").unwrap();
    let text = log::read(directory.path()).unwrap();
    assert_eq!(text, "yesterday\ntoday\n");
    assert!(!logs.join(format!("day-{}.log", today - 5)).exists());
    assert!(!logs.join("something-else.txt").exists());
    // No log at all is an empty one.
    assert_eq!(log::read(tempfile::tempdir().unwrap().path()).unwrap(), "");
}

/// Every `tracing` call in the core, read as text: the message and the fields.
fn logging_statements(directory: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(directory).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                logging_statements(&path, found);
            }
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let mut rest = text.as_str();
        while let Some(start) = rest.find("tracing::") {
            let after = &rest[start..];
            let is_call = ["info!", "warn!", "error!", "debug!", "trace!"]
                .iter()
                .any(|call| after["tracing::".len()..].starts_with(call));
            let end = after.find(");").map_or(after.len(), |end| end + 2);
            if is_call {
                found.push((path.display().to_string(), after[..end].to_owned()));
            }
            rest = &after["tracing::".len()..];
        }
    }
}

#[test]
fn d002_no_log_line_names_what_must_not_be_logged() {
    let mut found = Vec::new();
    logging_statements(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(found.len() >= 3, "the scan found {} calls", found.len());
    // What a log line must not carry: content, names, numbers, keys, tokens.
    let forbidden = [
        "body", "text", "name", "number", "phone", "key", "token", "password", "secret", "emoji",
        "title", "caption", "address", "email",
    ];
    for (file, statement) in found {
        // The words of the message itself are fine; only the data is looked at:
        // what follows `{`, `%` or `?` and the field names before `=`.
        let lower = statement.to_lowercase();
        for word in forbidden {
            let in_data = lower.contains(&format!("{word} ="))
                || lower.contains(&format!("{{{word}"))
                || lower.contains(&format!("%{word}"))
                || lower.contains(&format!("?{word}"));
            assert!(!in_data, "{file}: {statement}");
        }
    }
}

#[test]
fn d019_the_log_takes_only_the_cores_own_lines() {
    use tracing_subscriber::layer::SubscriberExt;

    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::fmt()
        .with_writer(Captured(lines.clone()))
        .finish()
        .with(log::own_lines());
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(target: "libsignal_service::sender", "a line of a library");
        tracing::info!(target: "flim_core::link", "a line of the core");
    });
    let text = String::from_utf8(lines.lock().unwrap().clone()).unwrap();
    assert!(text.contains("a line of the core"), "{text}");
    assert!(!text.contains("a line of a library"), "{text}");
}

#[derive(Clone)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl tracing_subscriber::fmt::MakeWriter<'_> for Captured {
    type Writer = Self;

    fn make_writer(&self) -> Self {
        self.clone()
    }
}
