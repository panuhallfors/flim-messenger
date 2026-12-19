// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Fetching from Signal. One message at a time: decrypted and stored together
//! with the changed encryption state in one transaction, and only then
//! acknowledged (decision 002).

use std::time::Duration;

use futures::StreamExt;
use libsignal_core::ServiceIdKind;
use libsignal_protocol::ServiceId;
use libsignal_service::{
    content::{Content, ContentBody, DataMessage, SyncMessage, sync_message},
    envelope::Envelope,
    messagepipe::{Incoming, MessagePipe, WebSocketRequestMessage},
    websocket::{Identified, SignalWebSocket},
};
use reqwest::Method;
use tokio::time::{Instant, timeout_at};

use crate::{
    Result,
    account::Account,
    blocking,
    client::Client,
    db::Db,
    flim_data::FlimData,
    messages::{self, ChatId, MessageKind, StoredMessage},
    protocol::Identity,
};

/// How long and how far to fetch.
#[derive(Clone, Copy)]
pub struct Limits {
    /// Stop by this time, finished or not.
    pub deadline: Instant,
    /// How long to stay connected after the queue is empty.
    pub linger: Duration,
}

#[derive(Default, uniffi::Record)]
pub struct FetchReport {
    /// New messages from others, to show or notify about.
    pub new_messages: Vec<StoredMessage>,
    pub envelopes: u32,
    /// Envelopes that could not be decrypted or understood.
    pub unreadable: u32,
    pub queue_emptied: bool,
}

/// What one envelope turned out to be.
pub(crate) enum Outcome {
    NewMessage(StoredMessage),
    /// Nothing to show: hidden data, a receipt, something already stored.
    Nothing,
    Unreadable,
}

/// Fetches until the queue is empty and `linger` has passed, or the deadline.
/// `on_message` hears of each new message as soon as it is stored.
pub async fn fetch(
    client: &mut Client,
    limits: Limits,
    mut on_message: impl FnMut(&StoredMessage),
) -> Result<FetchReport> {
    let socket = client.receiving_socket().await?;
    let stream = MessagePipe::from_socket(socket.clone()).stream();
    futures::pin_mut!(stream);

    let mut report = FetchReport::default();
    let mut deadline = limits.deadline;
    while let Ok(Some(incoming)) = timeout_at(deadline, stream.next()).await {
        match incoming? {
            Incoming::Envelope { envelope, ack } => {
                report.envelopes += 1;
                // On a storage failure `ack` is dropped, which makes Signal
                // deliver the envelope again.
                match process(client, envelope).await? {
                    Outcome::NewMessage(message) => {
                        on_message(&message);
                        report.new_messages.push(message);
                    }
                    Outcome::Nothing => {}
                    Outcome::Unreadable => report.unreadable += 1,
                }
                ack.ack();
            }
            Incoming::QueueEmpty => {
                report.queue_emptied = true;
                deadline = deadline.min(Instant::now() + limits.linger);
            }
        }
    }
    if report.envelopes > 0 {
        flush(socket).await;
    }
    Ok(report)
}

/// An acknowledgement is only queued when it is given, and the caller's runtime
/// may end right after. The answer to a later request shows it was written.
async fn flush(mut socket: SignalWebSocket<Identified>) {
    let keepalive = WebSocketRequestMessage::new(Method::GET)
        .path("/v1/keepalive")
        .build();
    // If this fails, Signal delivers the envelope again and it is recognised.
    let _ = tokio::time::timeout(Duration::from_secs(5), socket.request(keepalive)).await;
}

/// Decrypts and stores one envelope. An error means nothing was stored and the
/// envelope must not be acknowledged.
pub(crate) async fn process(client: &mut Client, envelope: Envelope) -> Result<Outcome> {
    let identity = match envelope.parse_destination_service_id().map(|id| id.kind()) {
        Some(ServiceIdKind::Pni) => Identity::Pni,
        _ => Identity::Aci,
    };
    let mut cipher = client.cipher(identity)?;
    let db = client.db.clone();

    db.take_failure();
    let transaction = db.transaction()?;
    let outcome = match cipher.open_envelope(envelope, &mut rand::rng()).await {
        Ok(Some(content)) => apply(&db, &client.account, content)?,
        Ok(None) => Outcome::Nothing,
        Err(error) => {
            if db.take_failure() {
                return Err(error.into());
            }
            // Signal would deliver it again to no avail, so it is dropped with
            // whatever it half changed. Only the kind of error is logged.
            tracing::warn!(kind = %error_kind(&error), "unreadable envelope");
            return Ok(Outcome::Unreadable);
        }
    };
    if db.take_failure() {
        return Err(rusqlite::Error::ExecuteReturnedResults.into());
    }
    transaction.commit()?;
    Ok(outcome)
}

/// The name of an error's variant, without any data it carries.
fn error_kind(error: &impl std::fmt::Debug) -> String {
    let text = format!("{error:?}");
    text.chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}

/// Puts a decrypted message into the database.
pub(crate) fn apply(db: &Db, account: &Account, content: Content) -> Result<Outcome> {
    let sender = content.metadata.sender;
    let own = ServiceId::from(account.aci());
    let sent_at = u64::try_from(content.metadata.client_timestamp.timestamp_millis()).unwrap_or(0);

    match content.body {
        ContentBody::DataMessage(message) => {
            let chat = group_of(&message).unwrap_or(ChatId::Contact(sender));
            if blocking::is_blocked(db, sender, &chat)? {
                return Ok(Outcome::Nothing);
            }
            if sender != own
                && let Some(data) = message.flim_data.as_deref().and_then(FlimData::read)
            {
                messages::saw_flim_user(db, &sender, sent_at, data.doorbell_token.as_deref())?;
            }
            store(db, chat, sender, sent_at, sender == own, message)
        }
        // Only the user's own devices may send these.
        ContentBody::SynchronizeMessage(_) if sender != own => Ok(Outcome::Nothing),
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Sent(sent)),
            ..
        }) => {
            let recipient = sent.parse_destination_service_id();
            let Some(message) = sent.message else {
                return Ok(Outcome::Nothing);
            };
            let Some(chat) = group_of(&message).or(recipient.map(ChatId::Contact)) else {
                return Ok(Outcome::Nothing);
            };
            let sent_at = message.timestamp.unwrap_or(sent_at);
            // Sent by the user on another device, so it is not news.
            store(db, chat, own, sent_at, true, message)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Blocked(blocked)),
            ..
        }) => {
            blocking::replace(db, &blocked)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage { read, .. }) if !read.is_empty() => {
            // Read on another device: the timers start now (decision 009).
            let now = messages::now();
            for read in read {
                let sender = read
                    .sender_aci
                    .as_deref()
                    .and_then(ServiceId::parse_from_service_id_string);
                if let (Some(sender), Some(sent_at)) = (sender, read.timestamp) {
                    messages::start_timer_of(db, &sender, sent_at, now)?;
                }
            }
            Ok(Outcome::Nothing)
        }
        _ => Ok(Outcome::Nothing),
    }
}

fn group_of(message: &DataMessage) -> Option<ChatId> {
    let key = message.group_v2.as_ref()?.master_key.as_deref()?;
    Some(ChatId::Group(key.try_into().ok()?))
}

/// Whether a message has content Flim cannot show yet. Without this and a body
/// there is nothing to display: a hidden message, a reaction, a timer change.
fn has_other_content(message: &DataMessage) -> bool {
    !message.attachments.is_empty()
        || !message.contact.is_empty()
        || message.sticker.is_some()
        || message.payment.is_some()
        || message.gift_badge.is_some()
        || message.poll_create.is_some()
}

fn store(
    db: &Db,
    chat: ChatId,
    sender: ServiceId,
    sent_at: u64,
    outgoing: bool,
    message: DataMessage,
) -> Result<Outcome> {
    messages::saw_chat(
        db,
        &chat,
        message.expire_timer.unwrap_or(0),
        message.expire_timer_version.unwrap_or(1),
    )?;
    let (kind, body) = match message.body.as_deref() {
        Some(body) if !body.is_empty() => (MessageKind::Text, body.to_owned()),
        _ if has_other_content(&message) => (MessageKind::Unsupported, String::new()),
        _ => return Ok(Outcome::Nothing),
    };
    let expires_in = message.expire_timer.unwrap_or(0);
    let stored = StoredMessage {
        chat_id: chat.to_text(),
        sender: sender.service_id_string(),
        sent_at,
        outgoing,
        kind,
        body,
        expires_in,
        // What the user sent runs from sending; what arrives, from being read.
        expire_start: (outgoing && expires_in > 0).then_some(sent_at),
    };
    Ok(if messages::insert(db, &stored)? && !outgoing {
        Outcome::NewMessage(stored)
    } else {
        Outcome::Nothing
    })
}
