// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Polls and contact cards as messages (decision 016). A poll or a card is a
//! message of its own kind whose body is the question or the name, so that
//! search, quotes and notifications have something to say. The rest is here.

use libsignal_service::proto::data_message::{Contact, PollCreate, PollVote, contact};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Error, Result, db::Db, messages};

/// Signal's limits for a poll.
const MOST_OPTIONS: usize = 10;
const MOST_TEXT: usize = 100;

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct PollOption {
    pub text: String,
    /// Who chose it, as account identifiers.
    pub voters: Vec<String>,
    /// The user chose it.
    pub mine: bool,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct PollView {
    pub question: String,
    pub allow_multiple: bool,
    /// The author has closed it: no more votes.
    pub closed: bool,
    pub options: Vec<PollOption>,
    /// How many people have voted.
    pub voters: u32,
}

/// What a contact card carries.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ContactCard {
    pub given_name: String,
    pub family_name: String,
    pub numbers: Vec<String>,
    pub emails: Vec<String>,
}

impl ContactCard {
    /// The name to show.
    pub fn display_name(&self) -> String {
        [self.given_name.as_str(), self.family_name.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub(crate) fn to_proto(&self) -> Contact {
        Contact {
            name: Some(contact::Name {
                given_name: Some(self.given_name.clone()),
                family_name: Some(self.family_name.clone()),
                ..Default::default()
            }),
            number: self
                .numbers
                .iter()
                .map(|value| contact::Phone {
                    value: Some(value.clone()),
                    r#type: Some(contact::phone::Type::Mobile as i32),
                    ..Default::default()
                })
                .collect(),
            email: self
                .emails
                .iter()
                .map(|value| contact::Email {
                    value: Some(value.clone()),
                    r#type: Some(contact::email::Type::Home as i32),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    fn from_proto(contact: &Contact) -> Self {
        let name = contact.name.clone().unwrap_or_default();
        Self {
            given_name: name.given_name.unwrap_or_default(),
            family_name: name.family_name.unwrap_or_default(),
            numbers: contact
                .number
                .iter()
                .filter_map(|n| n.value.clone())
                .collect(),
            emails: contact
                .email
                .iter()
                .filter_map(|e| e.value.clone())
                .collect(),
        }
    }
}

// --- Contact cards ----------------------------------------------------------

/// Keeps the card of a message that arrived or was written. Returns the body
/// the message is stored with.
pub(crate) fn card_body_of(contact: &Contact) -> String {
    ContactCard::from_proto(contact).display_name()
}

pub(crate) fn card_kept(db: &Db, message_id: i64, card: &ContactCard) -> Result<()> {
    let json = serde_json::to_string(card).map_err(|_| Error::Invalid("contact card"))?;
    db.run(|c| {
        c.execute(
            "INSERT OR REPLACE INTO shared_contacts (message_id, card) VALUES (?1, ?2)",
            params![message_id, json],
        )
    })?;
    Ok(())
}

pub(crate) fn card_received(db: &Db, message_id: i64, contact: &Contact) -> Result<()> {
    card_kept(db, message_id, &ContactCard::from_proto(contact))
}

pub fn card(db: &Db, message_id: i64) -> Result<Option<ContactCard>> {
    let json: Option<String> = db.run(|c| {
        c.query_row(
            "SELECT card FROM shared_contacts WHERE message_id = ?1",
            [message_id],
            |row| row.get(0),
        )
        .optional()
    })?;
    Ok(json.and_then(|json| serde_json::from_str(&json).ok()))
}

// --- Polls --------------------------------------------------------------------

/// Checks a poll the user wants to write.
pub(crate) fn check_new_poll(question: &str, options: &[String]) -> Result<()> {
    let text_ok = |text: &str| !text.trim().is_empty() && text.chars().count() <= MOST_TEXT;
    if !text_ok(question) || options.len() < 2 || options.len() > MOST_OPTIONS {
        return Err(Error::Invalid(
            "a poll needs a question and 2 to 10 choices",
        ));
    }
    if !options.iter().all(|option| text_ok(option)) {
        return Err(Error::Invalid("a choice is empty or too long"));
    }
    Ok(())
}

pub(crate) fn poll_kept(
    db: &Db,
    message_id: i64,
    allow_multiple: bool,
    options: &[String],
) -> Result<()> {
    let json = serde_json::to_string(options).map_err(|_| Error::Invalid("poll"))?;
    db.run(|c| {
        c.execute(
            "INSERT OR REPLACE INTO polls (message_id, allow_multiple, options) VALUES (?1, ?2, ?3)",
            params![message_id, allow_multiple, json],
        )
    })?;
    Ok(())
}

/// A poll arrived. What cannot be a poll is stored as the plain message it is.
pub(crate) fn poll_created(db: &Db, message_id: i64, create: &PollCreate) -> Result<()> {
    poll_kept(
        db,
        message_id,
        create.allow_multiple.unwrap_or(false),
        &create.options,
    )
}

/// Whether the poll that is this message is closed, and by whom it was written.
fn poll_state(db: &Db, message_id: i64) -> Result<Option<(bool, bool, Vec<String>)>> {
    let row: Option<(bool, bool, String)> = db.run(|c| {
        c.query_row(
            "SELECT allow_multiple, closed, options FROM polls WHERE message_id = ?1",
            [message_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
    })?;
    Ok(row.and_then(|(multiple, closed, options)| {
        serde_json::from_str(&options)
            .ok()
            .map(|o| (multiple, closed, o))
    }))
}

/// Whether these choices are a vote the poll can take.
fn acceptable(allow_multiple: bool, options: usize, indexes: &[u32]) -> bool {
    indexes.iter().all(|&i| (i as usize) < options) && (allow_multiple || indexes.len() <= 1)
}

/// Whether the user can vote so in this poll now, and the number of their vote.
pub(crate) fn check_vote(db: &Db, message_id: i64, own: &str, indexes: &[u32]) -> Result<u32> {
    let (multiple, closed, options) =
        poll_state(db, message_id)?.ok_or(Error::Invalid("not a poll"))?;
    if closed {
        return Err(Error::NotAllowed);
    }
    if !acceptable(multiple, options.len(), indexes) {
        return Err(Error::Invalid("not a vote this poll can take"));
    }
    Ok(latest_vote_count(db, message_id, own)? + 1)
}

/// A vote that arrived, or one the user cast. Only the newest of each
/// person's votes counts, which their count says.
pub(crate) fn vote_cast(
    db: &Db,
    message_id: i64,
    voter: &str,
    vote_count: u32,
    indexes: &[u32],
) -> Result<()> {
    let Some((multiple, closed, options)) = poll_state(db, message_id)? else {
        return Ok(());
    };
    // Nothing is counted after the poll is closed, or outside it.
    if closed || !acceptable(multiple, options.len(), indexes) {
        return Ok(());
    }
    let mut chosen = indexes.to_vec();
    chosen.sort_unstable();
    chosen.dedup();
    let json = serde_json::to_string(&chosen).map_err(|_| Error::Invalid("vote"))?;
    db.run(|c| {
        c.execute(
            "INSERT INTO poll_votes (message_id, voter, vote_count, indexes) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (message_id, voter) DO UPDATE
             SET vote_count = excluded.vote_count, indexes = excluded.indexes
             WHERE excluded.vote_count > poll_votes.vote_count",
            params![message_id, voter, vote_count, json],
        )
    })?;
    Ok(())
}

pub(crate) fn vote_of(vote: &PollVote) -> (u32, Vec<u32>) {
    (vote.vote_count.unwrap_or(0), vote.option_indexes.clone())
}

/// The poll closed by its author.
pub(crate) fn closed(db: &Db, message_id: i64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE polls SET closed = 1 WHERE message_id = ?1",
            [message_id],
        )
    })?;
    Ok(())
}

/// The number of this voter's latest vote, 0 if none.
pub(crate) fn latest_vote_count(db: &Db, message_id: i64, voter: &str) -> Result<u32> {
    Ok(db
        .run(|c| {
            c.query_row(
                "SELECT vote_count FROM poll_votes WHERE message_id = ?1 AND voter = ?2",
                params![message_id, voter],
                |row| row.get(0),
            )
            .optional()
        })?
        .unwrap_or(0))
}

/// How a poll stands, for the app. None if the message is not a poll.
pub fn poll(db: &Db, message_id: i64, own: &str) -> Result<Option<PollView>> {
    let Some(message) = messages::get(db, message_id)? else {
        return Ok(None);
    };
    let Some((allow_multiple, closed, options)) = poll_state(db, message_id)? else {
        return Ok(None);
    };
    let votes: Vec<(String, String)> = db.run(|c| {
        c.prepare("SELECT voter, indexes FROM poll_votes WHERE message_id = ?1 ORDER BY voter")?
            .query_map([message_id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })?;
    let mut shown: Vec<PollOption> = options
        .into_iter()
        .map(|text| PollOption {
            text,
            voters: Vec::new(),
            mine: false,
        })
        .collect();
    let mut voters = 0;
    for (voter, indexes) in votes {
        let chosen: Vec<usize> = serde_json::from_str(&indexes).unwrap_or_default();
        if chosen.is_empty() {
            continue;
        }
        voters += 1;
        for index in chosen {
            if let Some(option) = shown.get_mut(index) {
                option.mine |= voter == own;
                option.voters.push(voter.clone());
            }
        }
    }
    Ok(Some(PollView {
        question: message.body,
        allow_multiple,
        closed,
        options: shown,
        voters,
    }))
}
