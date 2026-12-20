// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Knowing about updates (decision 003): `flim.me/versions.json` names, per
//! platform, the newest version and the oldest one that still works:
//!
//! ```json
//! {"ios": {"newest": "0.3.0", "oldest": "0.2.0"}, "android": {…}}
//! ```
//!
//! The request carries nothing that identifies the user or the phone.

use std::collections::HashMap;

use serde::Deserialize;

use crate::{Error, Result, db::Db};

/// How often the file is read at most.
pub const CHECK_EVERY_SECONDS: i64 = 24 * 60 * 60;

const STATUS_KEY: &str = "update_status";
const CHECKED_KEY: &str = "update_checked_at";
/// The file as it was last read, to tell again after an update without asking.
const FILE_KEY: &str = "update_file";
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum UpdateStatus {
    /// This is the newest version, or the file has not been read yet.
    Current,
    /// A newer version exists: a quiet row in Settings and one dismissible note.
    Available,
    /// This version is too old: a banner that cannot be dismissed.
    Required,
}

#[derive(Deserialize)]
struct Versions {
    newest: String,
    oldest: String,
}

/// `major.minor.patch`, compared as numbers. A missing part is 0, and a
/// suffix such as `-beta` is ignored.
fn parse_version(text: &str) -> Result<[u64; 3]> {
    let mut parts = [0; 3];
    let mut given = text.split('-').next().unwrap_or_default().split('.');
    for part in &mut parts {
        if let Some(number) = given.next() {
            *part = number.parse().map_err(|_| Error::Invalid("version"))?;
        }
    }
    if given.next().is_some() {
        return Err(Error::Invalid("version"));
    }
    Ok(parts)
}

/// What the version file says about the installed version.
pub fn status_from_file(file: &[u8], platform: &str, installed: &str) -> Result<UpdateStatus> {
    let platforms: HashMap<String, Versions> =
        serde_json::from_slice(file).map_err(|_| Error::Invalid("version file"))?;
    let versions = platforms
        .get(platform)
        .ok_or(Error::Invalid("version file"))?;
    let installed = parse_version(installed)?;
    Ok(if installed < parse_version(&versions.oldest)? {
        UpdateStatus::Required
    } else if installed < parse_version(&versions.newest)? {
        UpdateStatus::Available
    } else {
        UpdateStatus::Current
    })
}

/// The last status found, which stays until the next check.
pub fn stored_status(db: &Db) -> Result<UpdateStatus> {
    Ok(match db.get(STATUS_KEY)?.as_deref() {
        Some(b"available") => UpdateStatus::Available,
        Some(b"required") => UpdateStatus::Required,
        _ => UpdateStatus::Current,
    })
}

fn is_due(db: &Db, now: i64) -> Result<bool> {
    let last = db
        .get(CHECKED_KEY)?
        .and_then(|bytes| <[u8; 8]>::try_from(bytes).ok())
        .map(i64::from_le_bytes);
    Ok(last.is_none_or(|last| now - last >= CHECK_EVERY_SECONDS || now < last))
}

fn store_status(db: &Db, status: UpdateStatus) -> Result<()> {
    let name: &[u8] = match status {
        UpdateStatus::Current => b"current",
        UpdateStatus::Available => b"available",
        UpdateStatus::Required => b"required",
    };
    db.set(STATUS_KEY, name)?;
    Ok(())
}

/// Reads the version file if it was last read more than a day ago, and
/// returns the status either way. `now` is in seconds since 1970.
pub async fn check(
    db: &Db,
    url: &str,
    platform: &str,
    installed: &str,
    now: i64,
) -> Result<UpdateStatus> {
    // The installed version may have changed since, so that an answer that Flim
    // must be updated no longer holds.
    if let Some(file) = db.get(FILE_KEY)? {
        store_status(db, status_from_file(&file, platform, installed)?)?;
    }
    if !is_due(db, now)? {
        return stored_status(db);
    }
    // A plain request: no cookies, no user agent, no account.
    let response = reqwest::Client::new()
        .get(url)
        .timeout(TIMEOUT)
        .send()
        .await?
        .error_for_status()?;
    let file = response.bytes().await?;
    let status = status_from_file(&file, platform, installed)?;
    store_status(db, status)?;
    db.set(FILE_KEY, &file)?;
    db.set(CHECKED_KEY, &now.to_le_bytes())?;
    Ok(status)
}
