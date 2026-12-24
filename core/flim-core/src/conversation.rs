// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What arrives in a conversation, and what it does to the chat (decisions
//! 012 and 013): text, replies, reactions, edits, deletions, receipts, timer
//! changes, and what Flim cannot show.

use libsignal_protocol::ServiceId;
use libsignal_service::content::DataMessage;
use prost::Message;
use rusqlite::{OptionalExtension, params};

use crate::{
    Result,
    db::Db,
    messages::{self, ChatId, MessageKind, MessageState, Quote, StoredMessage},
    receive::Outcome,
};

/// The highest protocol version this Flim understands. A message that needs a
/// higher one is shown as a placeholder (decision 013).
const KNOWN_PROTOCOL_VERSION: u32 = 8;

const FLAG_EXPIRATION_TIMER_UPDATE: u32 = 2;

/// A quiet line in a chat. The apps turn it into text (decision 005).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ChatEvent {
    /// Disappearing messages were turned on, changed or turned off. 0 is off.
    TimerChanged { seconds: u32 },
    /// Someone pinned a message.
    Pinned,
    /// The person's safety number changed.
    SafetyNumberChanged,
    /// A call (decision 018).
    Call { call: crate::calls::CallLine },
    /// Something changed in a group (decision 014).
    GroupChanged {
        change: crate::group_state::GroupChange,
    },
}

impl ChatEvent {
    pub(crate) fn to_text(&self) -> String {
        match self {
            Self::TimerChanged { seconds } => format!("timer:{seconds}"),
            Self::Pinned => "pinned".to_owned(),
            Self::SafetyNumberChanged => "safety".to_owned(),
            Self::Call { call } => format!("call:0:{}", call.code()),
            Self::GroupChanged { change } => {
                format!("group:{}", crate::group_state::encode(change))
            }
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        match text.split_once(':') {
            Some(("call", _)) => crate::calls::parse_body(text).map(|call| Self::Call { call }),
            Some(("group", rest)) => Some(Self::GroupChanged {
                change: crate::group_state::decode(rest)?,
            }),
            Some(("timer", seconds)) => Some(Self::TimerChanged {
                seconds: seconds.parse().ok()?,
            }),
            None if text == "pinned" => Some(Self::Pinned),
            None if text == "safety" => Some(Self::SafetyNumberChanged),
            _ => None,
        }
    }
}

/// What a data message turned out to be.
pub(crate) enum Shown {
    Nothing,
    Text(String),
    /// A message of a kind of its own: a poll or a contact card.
    Kind(MessageKind, String),
    Unsupported,
    Event(ChatEvent),
}

/// Whether a message has content Flim cannot show yet (decision 013).
fn needs_a_newer_flim(message: &DataMessage) -> bool {
    unsupported_reason(message).is_some()
}

/// What makes a message one Flim cannot show: the name of the feature, to
/// count by type, never what it says.
fn unsupported_reason(message: &DataMessage) -> Option<&'static str> {
    if message.required_protocol_version.unwrap_or(0) > KNOWN_PROTOCOL_VERSION {
        Some("newer protocol version")
    } else if message.payment.is_some() {
        Some("payment")
    } else if message.gift_badge.is_some() {
        Some("gift badge")
    } else {
        None
    }
}

/// The poll a vote is for: its message in this chat.
fn poll_of(
    db: &Db,
    chat: &ChatId,
    author: Option<&[u8]>,
    sent_at: Option<u64>,
) -> Result<Option<i64>> {
    let (Some(author), Some(sent_at)) = (author, sent_at) else {
        return Ok(None);
    };
    let Ok(uuid) = uuid::Uuid::from_slice(author) else {
        return Ok(None);
    };
    let author = ServiceId::from(libsignal_core::Aci::from(uuid)).service_id_string();
    Ok(messages::find(db, &chat.to_text(), &author, sent_at)?
        .filter(|message| message.kind == MessageKind::Poll)
        .map(|message| message.id))
}

pub(crate) fn classify(message: &DataMessage) -> Shown {
    // Stories, and what is said about them, are left out on purpose.
    if message.story_context.is_some() {
        return Shown::Nothing;
    }
    if message.pin_message.is_some() {
        return Shown::Event(ChatEvent::Pinned);
    }
    match message.body.as_deref() {
        _ if needs_a_newer_flim(message) => Shown::Unsupported,
        _ if let Some(create) = &message.poll_create
            && (2..=10).contains(&create.options.len()) =>
        {
            Shown::Kind(
                MessageKind::Poll,
                create.question.clone().unwrap_or_default(),
            )
        }
        _ if let Some(contact) = message.contact.first() => {
            Shown::Kind(MessageKind::Contact, crate::shared::card_body_of(contact))
        }
        // Files and stickers are shown as files; the text is their caption.
        body if !files_of(message).is_empty() => Shown::Text(body.unwrap_or_default().to_owned()),
        Some(body) if !body.is_empty() => Shown::Text(body.to_owned()),
        // Hidden Flim data, an unpin, and what has nothing to show.
        _ => Shown::Nothing,
    }
}

/// The files of a message: its attachments, or its sticker, which is shown
/// as a picture.
pub(crate) fn files_of(message: &DataMessage) -> Vec<libsignal_service::proto::AttachmentPointer> {
    let mut files = message.attachments.clone();
    if let Some(data) = message
        .sticker
        .as_ref()
        .and_then(|sticker| sticker.data.clone())
    {
        files.push(data);
    }
    files
}

fn quote_of(message: &DataMessage) -> Option<Quote> {
    let quote = message.quote.as_ref()?;
    Some(Quote {
        author: quote.author_aci.clone()?,
        sent_at: quote.id?,
        body: quote.text.clone().unwrap_or_default(),
    })
}

/// The preview that came with a message. Only its text is used: the receiver
/// never contacts the linked page.
fn preview_of(message: &DataMessage) -> Option<crate::link_preview::Preview> {
    let preview = message.preview.first()?;
    Some(crate::link_preview::Preview {
        url: preview.url.clone()?,
        title: preview.title.clone().unwrap_or_default(),
        description: preview.description.clone().unwrap_or_default(),
    })
}

/// A message as it will be stored, before it has a number.
pub(crate) struct Incoming<'a> {
    pub chat: ChatId,
    pub sender: ServiceId,
    pub sent_at: u64,
    /// Sent by the user, on this or another device.
    pub outgoing: bool,
    pub message: &'a DataMessage,
}

/// Applies a data message: a new message, or a change to an earlier one.
pub(crate) fn apply_data(db: &Db, incoming: Incoming<'_>) -> Result<Outcome> {
    let Incoming {
        chat,
        sender,
        sent_at,
        outgoing,
        message,
    } = incoming;
    let sender_text = sender.service_id_string();
    if let (ChatId::Group(_), Some(group)) = (&chat, &message.group_v2) {
        // A newer revision than the one on the phone means the group changed.
        crate::group_state::note_revision(db, &chat, group.revision.unwrap_or(0))?;
    }

    if let (ChatId::Group(_), Some(update)) = (&chat, &message.group_call_update) {
        if let Some(era) = update.era_id.as_deref().filter(|era| !era.is_empty()) {
            crate::calls::group_call_started(db, &chat, &sender, era, sent_at)?;
        }
        return Ok(Outcome::Nothing);
    }
    if let Some(delete) = &message.delete {
        if let Some(target) = delete.target_sent_timestamp {
            delete_for_everyone(db, &chat, &sender_text, target)?;
        }
        return Ok(Outcome::Nothing);
    }
    if let Some(reaction) = &message.reaction {
        if let (Some(emoji), Some(author), Some(target)) = (
            reaction.emoji.as_deref(),
            reaction.target_author_aci.as_deref(),
            reaction.target_sent_timestamp,
        ) {
            react(
                db,
                &chat,
                &sender_text,
                author,
                target,
                (!reaction.remove.unwrap_or(false)).then_some(emoji),
                sent_at,
            )?;
        }
        return Ok(Outcome::Nothing);
    }

    if let Some(vote) = &message.poll_vote {
        if let Some(target) = poll_of(
            db,
            &chat,
            vote.target_author_aci_binary.as_deref(),
            vote.target_sent_timestamp,
        )? {
            let (count, indexes) = crate::shared::vote_of(vote);
            crate::shared::vote_cast(db, target, &sender_text, count, &indexes)?;
        } else if let Some(author) = vote
            .target_author_aci_binary
            .as_deref()
            .and_then(|a| uuid::Uuid::from_slice(a).ok())
            && let Some(sent_at) = vote.target_sent_timestamp
        {
            // The poll has not arrived yet: the vote waits for it. A message
            // that is not a poll gets no votes.
            let author = ServiceId::from(libsignal_core::Aci::from(author)).service_id_string();
            if messages::find(db, &chat.to_text(), &author, sent_at)?.is_some() {
                return Ok(Outcome::Nothing);
            }
            wait(
                db,
                &chat,
                &author,
                sent_at,
                WaitingKind::Vote,
                message.encode_to_vec(),
                Some(&sender_text),
            )?;
        }
        return Ok(Outcome::Nothing);
    }
    if let Some(terminate) = &message.poll_terminate {
        // Only the one who wrote a poll can close it.
        if let Some(target) = terminate.target_sent_timestamp
            && let Some(poll) = messages::find(db, &chat.to_text(), &sender_text, target)?
        {
            crate::shared::closed(db, poll.id)?;
        }
        return Ok(Outcome::Nothing);
    }

    let timer = message.expire_timer.unwrap_or(0);
    let version = message.expire_timer_version.unwrap_or(1);
    let (before, _) = messages::expire_timer(db, &chat)?;
    messages::saw_chat(db, &chat, timer, version)?;
    let (after, _) = messages::expire_timer(db, &chat)?;
    if message.flags.unwrap_or(0) & FLAG_EXPIRATION_TIMER_UPDATE != 0 {
        // A change of the timer is a line in the chat, once.
        if before != after {
            store(
                db,
                &chat,
                &sender_text,
                sent_at,
                outgoing,
                (
                    MessageKind::Event,
                    ChatEvent::TimerChanged { seconds: after }.to_text(),
                ),
                None,
                0,
            )?;
        }
        return Ok(Outcome::Nothing);
    }

    let (kind, body) = match classify(message) {
        Shown::Nothing => return Ok(Outcome::Nothing),
        Shown::Text(body) => (MessageKind::Text, body),
        Shown::Kind(kind, body) => (kind, body),
        Shown::Unsupported => {
            // Counted by type in the log, to see what to support next.
            tracing::info!(
                kind = unsupported_reason(message),
                "message Flim cannot show"
            );
            (MessageKind::Unsupported, String::new())
        }
        Shown::Event(event) => (MessageKind::Event, event.to_text()),
    };
    let original = (kind == MessageKind::Unsupported).then(|| message.encode_to_vec());
    let stored = store(
        db,
        &chat,
        &sender_text,
        sent_at,
        outgoing,
        (kind, body),
        original.as_deref(),
        timer,
    )?;
    let mut stored = match stored {
        Some(stored) => stored,
        None => return Ok(Outcome::Nothing),
    };
    if let Some(quote) = quote_of(message) {
        db.run(|c| {
            c.execute(
                "UPDATE messages SET quote_author = ?1, quote_sent_at = ?2, quote_body = ?3 WHERE id = ?4",
                params![quote.author, quote.sent_at as i64, quote.body, stored.id],
            )
        })?;
        stored.quote = Some(quote);
    }
    if let Some(preview) = preview_of(message) {
        db.run(|c| {
            c.execute(
                "UPDATE messages SET preview_url = ?1, preview_title = ?2, preview_description = ?3 WHERE id = ?4",
                params![preview.url, preview.title, preview.description, stored.id],
            )
        })?;
        stored.preview = Some(preview);
    }
    let files = files_of(message);
    if !files.is_empty() {
        crate::attachments::note_received(db, stored.id, &files)?;
    }
    match stored.kind {
        MessageKind::Poll => {
            if let Some(create) = &message.poll_create {
                crate::shared::poll_created(db, stored.id, create)?;
                apply_waiting_votes(db, &stored)?;
            }
        }
        MessageKind::Contact => {
            if let Some(contact) = message.contact.first() {
                crate::shared::card_received(db, stored.id, contact)?;
            }
        }
        _ => {}
    }
    if message.is_view_once.unwrap_or(false) {
        db.run(|c| {
            c.execute(
                "UPDATE messages SET view_once = 1 WHERE id = ?1",
                [stored.id],
            )
        })?;
    }
    let stored = messages::get(db, stored.id)?.unwrap_or(stored);
    // Only messages from others, and not lines of the chat, are news.
    Ok(if !outgoing && stored.kind != MessageKind::Event {
        Outcome::NewMessage(stored)
    } else {
        Outcome::Nothing
    })
}

#[allow(clippy::too_many_arguments)]
fn store(
    db: &Db,
    chat: &ChatId,
    sender: &str,
    sent_at: u64,
    outgoing: bool,
    (kind, body): (MessageKind, String),
    original: Option<&[u8]>,
    expires_in: u32,
) -> Result<Option<StoredMessage>> {
    let mut stored = StoredMessage {
        id: 0,
        chat_id: chat.to_text(),
        sender: sender.to_owned(),
        sent_at,
        received_at: messages::now(),
        outgoing,
        kind,
        body,
        expires_in,
        // What the user sent runs from sending; what arrives, from being read.
        expire_start: (outgoing && expires_in > 0).then_some(sent_at),
        state: MessageState::Sent,
        quote: None,
        preview: None,
        attachments: Vec::new(),
        view_once: false,
        edited: false,
        deleted: false,
        read: outgoing || kind == MessageKind::Event,
    };
    let Some(id) = messages::insert(db, &stored, original)? else {
        return Ok(None);
    };
    stored.id = id;
    // A change that was waiting may have changed it already.
    messages::get(db, id)
}

/// An edit that names a message of the sender's: its text is replaced, and the
/// old text kept (decision 012). Without the message it waits for it.
pub(crate) fn apply_edit(
    db: &Db,
    chat: &ChatId,
    sender: &ServiceId,
    target: u64,
    edited: &DataMessage,
) -> Result<()> {
    let author = sender.service_id_string();
    match messages::find(db, &chat.to_text(), &author, target)? {
        Some(message) => edit(db, &message, edited.body.as_deref().unwrap_or_default()),
        None => wait(
            db,
            chat,
            &author,
            target,
            WaitingKind::Edit,
            edited.encode_to_vec(),
            None,
        ),
    }
}

pub(crate) fn edit_stored(db: &Db, message: &StoredMessage, body: &str) -> Result<()> {
    edit(db, message, body)
}

fn edit(db: &Db, message: &StoredMessage, body: &str) -> Result<()> {
    if message.deleted || message.kind != MessageKind::Text || body.is_empty() {
        return Ok(());
    }
    db.atomically(|c| {
        let version: i64 = c.query_row(
            "SELECT COUNT(*) + 1 FROM edit_history WHERE message_id = ?1",
            [message.id],
            |row| row.get(0),
        )?;
        c.execute(
            "INSERT INTO edit_history (message_id, version, body) VALUES (?1, ?2, ?3)",
            params![message.id, version, message.body],
        )?;
        c.execute(
            "UPDATE messages SET body = ?1, edited = 1 WHERE id = ?2",
            params![body, message.id],
        )
    })?;
    Ok(())
}

/// The texts a message had before it was edited, oldest first.
pub fn earlier_versions(db: &Db, message_id: i64) -> Result<Vec<String>> {
    Ok(db.run(|c| {
        c.prepare("SELECT body FROM edit_history WHERE message_id = ?1 ORDER BY version")?
            .query_map([message_id], |row| row.get(0))?
            .collect()
    })?)
}

/// "This message was deleted": the author took it back from everyone.
pub(crate) fn delete_for_everyone(db: &Db, chat: &ChatId, author: &str, target: u64) -> Result<()> {
    match messages::find(db, &chat.to_text(), author, target)? {
        Some(message) => {
            db.atomically(|c| {
                c.execute("DELETE FROM edit_history WHERE message_id = ?1", [message.id])?;
                c.execute(
                    "DELETE FROM reactions WHERE chat_id = ?1 AND target_author = ?2 AND target_sent_at = ?3",
                    params![message.chat_id, message.sender, message.sent_at as i64],
                )?;
                // The files go at the next sweep.
                c.execute("DELETE FROM attachments WHERE message_id = ?1", [message.id])?;
                // The words and what was kept of the original go; the place stays.
                c.execute(
                    "UPDATE messages SET deleted = 1, body = '', original = NULL, quote_author = NULL,
                     quote_sent_at = NULL, quote_body = NULL, preview_url = NULL, preview_title = NULL,
                     preview_description = NULL, view_once = 0, kind = 0 WHERE id = ?1",
                    [message.id],
                )
            })?;
            Ok(())
        }
        None => wait(
            db,
            chat,
            author,
            target,
            WaitingKind::Delete,
            Vec::new(),
            None,
        ),
    }
}

/// A person's reaction to a message, or its removal (`emoji` is `None`). One
/// reaction for each person and message. It may arrive before the message.
pub(crate) fn react(
    db: &Db,
    chat: &ChatId,
    reactor: &str,
    target_author: &str,
    target: u64,
    emoji: Option<&str>,
    at: u64,
) -> Result<()> {
    db.run(|c| match emoji {
        Some(emoji) => c.execute(
            "INSERT INTO reactions (chat_id, target_author, target_sent_at, reactor, emoji, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (chat_id, target_author, target_sent_at, reactor)
             DO UPDATE SET emoji = ?5, at = ?6 WHERE ?6 >= at",
            params![
                chat.to_text(),
                target_author,
                target as i64,
                reactor,
                emoji,
                at as i64
            ],
        ),
        None => c.execute(
            "DELETE FROM reactions WHERE chat_id = ?1 AND target_author = ?2
             AND target_sent_at = ?3 AND reactor = ?4 AND at <= ?5",
            params![
                chat.to_text(),
                target_author,
                target as i64,
                reactor,
                at as i64
            ],
        ),
    })?;
    if let Some(emoji) = emoji {
        crate::notify::reaction(db, chat, reactor, target, emoji, at)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum WaitingKind {
    Edit = 0,
    Delete = 1,
    Vote = 2,
}

fn wait(
    db: &Db,
    chat: &ChatId,
    author: &str,
    target: u64,
    kind: WaitingKind,
    payload: Vec<u8>,
    voter: Option<&str>,
) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO waiting_changes (chat_id, target_author, target_sent_at, kind, payload, at, voter)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![chat.to_text(), author, target as i64, kind as u8, payload, messages::now() as i64, voter],
        )
    })?;
    Ok(())
}

/// Applies the edits and deletions that arrived before this message. The votes
/// wait until the poll itself is kept (`apply_waiting_votes`).
pub(crate) fn apply_waiting(db: &Db, message: &StoredMessage) -> Result<()> {
    let waiting: Vec<(i64, u8, Vec<u8>)> = db.run(|c| {
        c.prepare(
            "SELECT rowid, kind, payload FROM waiting_changes
             WHERE chat_id = ?1 AND target_author = ?2 AND target_sent_at = ?3 AND kind != 2
             ORDER BY at, rowid",
        )?
        .query_map(
            params![message.chat_id, message.sender, message.sent_at as i64],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?
        .collect()
    })?;
    for (rowid, kind, payload) in waiting {
        let current = messages::find(db, &message.chat_id, &message.sender, message.sent_at)?;
        if let Some(current) = current {
            if kind == WaitingKind::Delete as u8 {
                delete_for_everyone(
                    db,
                    &ChatId::parse(&current.chat_id)?,
                    &current.sender,
                    current.sent_at,
                )?;
            } else if let Ok(edited) = DataMessage::decode(payload.as_slice()) {
                edit(db, &current, edited.body.as_deref().unwrap_or_default())?;
            }
        }
        db.run(|c| c.execute("DELETE FROM waiting_changes WHERE rowid = ?1", [rowid]))?;
    }
    Ok(())
}

/// Counts the votes that arrived before this poll, once its choices are kept.
pub(crate) fn apply_waiting_votes(db: &Db, poll: &StoredMessage) -> Result<()> {
    let waiting: Vec<(i64, String, Vec<u8>)> = db.run(|c| {
        c.prepare(
            "SELECT rowid, voter, payload FROM waiting_changes
             WHERE chat_id = ?1 AND target_author = ?2 AND target_sent_at = ?3 AND kind = 2
             ORDER BY at, rowid",
        )?
        .query_map(
            params![poll.chat_id, poll.sender, poll.sent_at as i64],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?
        .collect()
    })?;
    for (rowid, voter, payload) in waiting {
        if let Ok(vote) = DataMessage::decode(payload.as_slice())
            && let Some(vote) = &vote.poll_vote
        {
            let (count, indexes) = crate::shared::vote_of(vote);
            crate::shared::vote_cast(db, poll.id, &voter, count, &indexes)?;
        }
        db.run(|c| c.execute("DELETE FROM waiting_changes WHERE rowid = ?1", [rowid]))?;
    }
    Ok(())
}

/// A receipt from `recipient` for the user's messages sent at these times.
/// `kind` is `Delivered` or `Read`. The state shown is the furthest any
/// recipient has reached.
pub(crate) fn receipts(
    db: &Db,
    recipient: &ServiceId,
    kind: MessageState,
    sent_at: &[u64],
    at: u64,
) -> Result<()> {
    let recipient = recipient.service_id_string();
    for sent_at in sent_at {
        db.atomically(|c| {
            let Some(id) = c
                .query_row(
                    "SELECT id FROM messages WHERE outgoing AND sent_at = ?1",
                    [*sent_at as i64],
                    |row| row.get::<_, i64>(0),
                )
                .optional()?
            else {
                return Ok(());
            };
            c.execute(
                "INSERT INTO receipts (message_id, recipient, kind, at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (message_id, recipient) DO UPDATE SET kind = ?3, at = ?4
                 WHERE ?3 > kind",
                params![id, recipient, kind as u8, at as i64],
            )?;
            // A failed or unsent message that is reported as delivered was sent.
            c.execute(
                "UPDATE messages SET state = (SELECT MAX(kind) FROM receipts WHERE message_id = ?1),
                 expire_start = CASE WHEN expires_in > 0 THEN COALESCE(expire_start, ?2) END
                 WHERE id = ?1 AND state < (SELECT MAX(kind) FROM receipts WHERE message_id = ?1)",
                params![id, at as i64],
            )?;
            Ok(())
        })?;
    }
    Ok(())
}

/// Who has had or read one of the user's messages, and when.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Receipt {
    pub recipient: String,
    pub state: MessageState,
    pub at: u64,
}

pub fn receipts_of(db: &Db, message_id: i64) -> Result<Vec<Receipt>> {
    Ok(db.run(|c| {
        c.prepare("SELECT recipient, kind, at FROM receipts WHERE message_id = ?1 ORDER BY at")?
            .query_map([message_id], |row| {
                Ok(Receipt {
                    recipient: row.get(0)?,
                    state: MessageState::from_code(row.get(1)?),
                    at: row.get::<_, i64>(2)? as u64,
                })
            })?
            .collect()
    })?)
}

/// Reads again what Flim could not show, now that this version may (decision
/// 013). Returns how many messages can be shown now.
pub fn reread_unsupported(db: &Db) -> Result<usize> {
    let kept: Vec<(i64, Vec<u8>)> = db.run(|c| {
        c.prepare("SELECT id, original FROM messages WHERE kind = 1 AND original IS NOT NULL")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })?;
    let mut shown = 0;
    for (id, original) in kept {
        let Ok(message) = DataMessage::decode(original.as_slice()) else {
            continue;
        };
        if let Shown::Text(body) = classify(&message)
            && !needs_a_newer_flim(&message)
        {
            db.run(|c| {
                c.execute(
                    "UPDATE messages SET kind = 0, body = ?1, original = NULL WHERE id = ?2",
                    params![body, id],
                )
            })?;
            shown += 1;
        }
    }
    Ok(shown)
}

/// The user answered a message request on another device (decision 015).
pub(crate) fn apply_request_response(
    db: &Db,
    response: &libsignal_service::proto::sync_message::MessageRequestResponse,
) -> Result<()> {
    use libsignal_service::proto::sync_message::message_request_response::Type;
    let chat = match (&response.thread_aci, &response.group_id) {
        (Some(aci), _) => ServiceId::parse_from_service_id_string(aci).map(ChatId::Contact),
        (None, Some(group)) => crate::groups::chat_of_group_id(db, group)?,
        _ => None,
    };
    let Some(chat) = chat else { return Ok(()) };
    match response.r#type.and_then(|t| Type::try_from(t).ok()) {
        Some(Type::Accept) => crate::chats::accepted(db, &chat),
        Some(Type::Delete) => crate::chats::delete(db, &chat),
        Some(Type::Block | Type::BlockAndSpam) => crate::blocking::add_locally(db, &chat),
        Some(Type::BlockAndDelete) => {
            crate::blocking::add_locally(db, &chat)?;
            crate::chats::delete(db, &chat)
        }
        _ => Ok(()),
    }
}

/// The user changed the timer of a chat: it applies from now, and the chat
/// shows a quiet line.
pub(crate) fn timer_set(
    db: &Db,
    chat: &ChatId,
    own: &ServiceId,
    at: u64,
    seconds: u32,
    version: u32,
) -> Result<()> {
    messages::saw_chat(db, chat, seconds, version)?;
    store(
        db,
        chat,
        &own.service_id_string(),
        at,
        true,
        (
            MessageKind::Event,
            ChatEvent::TimerChanged { seconds }.to_text(),
        ),
        None,
        0,
    )?;
    Ok(())
}

/// A person's key was replaced: the chat shows a line, and a verified mark is
/// withdrawn until the user confirms (decision 015).
pub(crate) fn key_changed(db: &Db, address: &str) -> Result<()> {
    let Some(person) = ServiceId::parse_from_service_id_string(address) else {
        return Ok(());
    };
    crate::safety::key_changed(db, address)?;
    let chat = ChatId::Contact(person);
    // Someone the user only shares a group with has no chat to show it in, and
    // must not get one that looks like a message request.
    if !messages::chats(db)?.contains(&chat.to_text()) {
        return Ok(());
    }
    let mut at = messages::now();
    // Two changes in the same millisecond are still two lines.
    while messages::find(db, &chat.to_text(), address, at)?.is_some() {
        at += 1;
    }
    store(
        db,
        &chat,
        address,
        at,
        false,
        (MessageKind::Event, ChatEvent::SafetyNumberChanged.to_text()),
        None,
        0,
    )?;
    Ok(())
}

/// Reads again what Flim could not show, once after each new version of the
/// core, so that an update that adds support shows earlier messages
/// (decision 013).
pub fn reread_after_update(db: &Db) -> Result<usize> {
    const KEY: &str = "reread_version";
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    if db.get(KEY)?.as_deref() == Some(version) {
        return Ok(0);
    }
    let shown = reread_unsupported(db)?;
    db.set(KEY, version)?;
    Ok(shown)
}

/// A change in a group, as a quiet line in its chat. The same change at the
/// same time is only one line.
pub(crate) fn group_line(
    db: &Db,
    chat: &ChatId,
    change: &crate::group_state::GroupChange,
    at: u64,
) -> Result<()> {
    store(
        db,
        chat,
        "group",
        at,
        false,
        (MessageKind::Event, ChatEvent::group(change).to_text()),
        None,
        0,
    )?;
    Ok(())
}

/// A call as a quiet line in a chat; a missed call is unread. Returns the
/// line's number.
pub(crate) fn call_line(
    db: &Db,
    chat: &ChatId,
    at: u64,
    body: &str,
    unread: bool,
) -> Result<Option<i64>> {
    let mut at = at;
    while messages::find(db, &chat.to_text(), "call", at)?.is_some() {
        at += 1;
    }
    let stored = store(
        db,
        chat,
        "call",
        at,
        false,
        (MessageKind::Event, body.to_owned()),
        None,
        0,
    )?;
    if let (true, Some(stored)) = (unread, &stored) {
        db.run(|c| c.execute("UPDATE messages SET read = 0 WHERE id = ?1", [stored.id]))?;
    }
    Ok(stored.map(|stored| stored.id))
}
