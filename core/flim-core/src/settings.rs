// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What is set in Flim itself (decision 019). Receipts, typing indicators and
//! link previews follow the Signal account until the user changes them here,
//! and changing them here does not change the user's other devices.

use libsignal_service::content::sync_message::Configuration;

use crate::{Result, db::Db};

/// Whether summaries of voice messages are sent to people who do not use Flim
/// (decision 023).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SummaryChoice {
    /// Asked once, the first time one could go.
    Ask,
    On,
    Off,
}

/// What the user has chosen in Flim. `None` follows the Signal account.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Settings {
    pub reaction_notifications: bool,
    pub read_receipts: Option<bool>,
    pub typing_indicators: Option<bool>,
    pub link_previews: Option<bool>,
    pub send_summaries: SummaryChoice,
}

/// What is in force: the choice here, or else the account's, or else off, until
/// the account has told us what it has (a new link asks for it at once).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct InForce {
    pub read_receipts: bool,
    pub typing_indicators: bool,
    pub link_previews: bool,
}

const REACTIONS: &str = "setting:reactions";
const SUMMARIES: &str = "setting:summaries";

fn flag(db: &Db, key: &str) -> Result<Option<bool>> {
    Ok(db.get(key)?.map(|value| value == b"1"))
}

fn put_flag(db: &Db, key: &str, value: Option<bool>) -> Result<()> {
    match value {
        Some(value) => db.set(key, if value { b"1" } else { b"0" })?,
        None => {
            db.run(|c| c.execute("DELETE FROM kv WHERE key = ?1", [key]))?;
        }
    }
    Ok(())
}

pub fn get(db: &Db) -> Result<Settings> {
    Ok(Settings {
        reaction_notifications: flag(db, REACTIONS)?.unwrap_or(true),
        read_receipts: flag(db, "setting:read_receipts")?,
        typing_indicators: flag(db, "setting:typing")?,
        link_previews: flag(db, "setting:link_previews")?,
        send_summaries: match db.get(SUMMARIES)?.as_deref() {
            Some(b"1") => SummaryChoice::On,
            Some(b"0") => SummaryChoice::Off,
            _ => SummaryChoice::Ask,
        },
    })
}

pub fn set(db: &Db, settings: &Settings) -> Result<()> {
    put_flag(db, REACTIONS, Some(settings.reaction_notifications))?;
    put_flag(db, "setting:read_receipts", settings.read_receipts)?;
    put_flag(db, "setting:typing", settings.typing_indicators)?;
    put_flag(db, "setting:link_previews", settings.link_previews)?;
    put_flag(
        db,
        SUMMARIES,
        match settings.send_summaries {
            SummaryChoice::Ask => None,
            SummaryChoice::On => Some(true),
            SummaryChoice::Off => Some(false),
        },
    )
}

pub fn in_force(db: &Db) -> Result<InForce> {
    let settings = get(db)?;
    let account = |key| flag(db, key);
    Ok(InForce {
        read_receipts: settings
            .read_receipts
            .or(account("account:read_receipts")?)
            .unwrap_or(false),
        typing_indicators: settings
            .typing_indicators
            .or(account("account:typing")?)
            .unwrap_or(false),
        link_previews: settings
            .link_previews
            .or(account("account:link_previews")?)
            .unwrap_or(false),
    })
}

/// The account's own settings, as the main device sent them.
pub(crate) fn account_configuration(db: &Db, configuration: &Configuration) -> Result<()> {
    put_flag(db, "account:read_receipts", configuration.read_receipts)?;
    put_flag(db, "account:typing", configuration.typing_indicators)?;
    put_flag(db, "account:link_previews", configuration.link_previews)
}
