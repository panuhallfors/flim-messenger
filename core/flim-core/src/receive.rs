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
    proto::receipt_message,
    websocket::{Identified, SignalWebSocket},
};
use reqwest::Method;
use tokio::time::{Instant, timeout_at};

use crate::{
    Result,
    account::Account,
    blocking,
    client::Client,
    conversation::{self, Incoming as Arrived},
    db::Db,
    flim_data::FlimData,
    messages::{self, ChatId, MessageState, StoredMessage},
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
// Made and used for one envelope at a time, so its size does not matter.
#[allow(clippy::large_enum_variant)]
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
    let outcome = apply_content(db, account, content)?;
    if let Outcome::NewMessage(message) = &outcome {
        crate::notify::message(db, message)?;
    }
    Ok(outcome)
}

fn apply_content(db: &Db, account: &Account, content: Content) -> Result<Outcome> {
    let sender = content.metadata.sender;
    let own = ServiceId::from(account.aci());
    let sent_at = u64::try_from(content.metadata.client_timestamp.timestamp_millis()).unwrap_or(0);
    let server_at =
        u64::try_from(content.metadata.server_timestamp.timestamp_millis()).unwrap_or(0);

    match content.body {
        ContentBody::DataMessage(message) => {
            let chat = group_of(&message).unwrap_or(ChatId::Contact(sender));
            if blocking::is_blocked(db, sender, &chat)? {
                return Ok(Outcome::Nothing);
            }
            crate::typing::stopped(db, &chat, &sender)?;
            if sender != own
                && let Some(data) = message.flim_data.as_deref().and_then(FlimData::read)
            {
                let first = messages::flim_user_seen(db, &sender)?.is_none();
                messages::saw_flim_user(db, &sender, sent_at)?;
                crate::automatic::arrived(db, &chat, &data, first, messages::now())?;
                if apply_brief(db, &chat, &sender, sent_at, server_at, &message, &data)? {
                    return Ok(Outcome::Nothing);
                }
                if let Some(token) = data.doorbell_token.as_deref() {
                    crate::doorbell::remember(db, &chat, &sender.service_id_string(), token)?;
                }
            }
            conversation::apply_data(
                db,
                Arrived {
                    chat,
                    sender,
                    sent_at,
                    outgoing: sender == own,
                    message: &message,
                },
            )
        }
        ContentBody::TypingMessage(typing) => {
            crate::typing::apply(db, &sender, &typing, messages::now())?;
            Ok(Outcome::Nothing)
        }
        // Never answered: Flim cannot take calls (decision 018).
        ContentBody::CallMessage(call) => {
            crate::calls::apply_message(db, &sender, sent_at, messages::now(), &call)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::EditMessage(edit) => {
            let (Some(target), Some(message)) = (edit.target_sent_timestamp, edit.data_message)
            else {
                return Ok(Outcome::Nothing);
            };
            let chat = group_of(&message).unwrap_or(ChatId::Contact(sender));
            if blocking::is_blocked(db, sender, &chat)? {
                return Ok(Outcome::Nothing);
            }
            conversation::apply_edit(db, &chat, &sender, target, &message)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::ReceiptMessage(receipt) => {
            let kind = match receipt
                .r#type
                .and_then(|t| receipt_message::Type::try_from(t).ok())
            {
                Some(receipt_message::Type::Delivery) => MessageState::Delivered,
                Some(receipt_message::Type::Read) => MessageState::Read,
                _ => return Ok(Outcome::Nothing),
            };
            // "If off, you won't see others' either" (decision 019).
            if kind == MessageState::Read && !crate::settings::in_force(db)?.read_receipts {
                return Ok(Outcome::Nothing);
            }
            conversation::receipts(db, &sender, kind, &receipt.timestamp, messages::now())?;
            Ok(Outcome::Nothing)
        }
        // Only the user's own devices may send these.
        ContentBody::SynchronizeMessage(_) if sender != own => Ok(Outcome::Nothing),
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Sent(sent)),
            ..
        }) => {
            let recipient = sent.parse_destination_service_id();
            if let Some(edit) = sent.edit_message {
                let (Some(target), Some(message)) = (edit.target_sent_timestamp, edit.data_message)
                else {
                    return Ok(Outcome::Nothing);
                };
                if let Some(chat) = group_of(&message).or(recipient.map(ChatId::Contact)) {
                    conversation::apply_edit(db, &chat, &own, target, &message)?;
                }
                return Ok(Outcome::Nothing);
            }
            let Some(message) = sent.message else {
                return Ok(Outcome::Nothing);
            };
            let Some(chat) = group_of(&message).or(recipient.map(ChatId::Contact)) else {
                return Ok(Outcome::Nothing);
            };
            let sent_at = message.timestamp.unwrap_or(sent_at);
            // Another Flim of the user's made it (decisions 021 and 023).
            if let Some(data) = message.flim_data.as_deref().and_then(FlimData::read)
                && apply_brief(db, &chat, &own, sent_at, server_at, &message, &data)?
            {
                return Ok(Outcome::Nothing);
            }
            // Sent by the user on another device, so it is not news.
            conversation::apply_data(
                db,
                Arrived {
                    chat,
                    sender: own,
                    sent_at,
                    outgoing: true,
                    message: &message,
                },
            )?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Blocked(blocked)),
            ..
        }) => {
            blocking::replace(db, &blocked)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Configuration(configuration)),
            ..
        }) => {
            crate::settings::account_configuration(db, &configuration)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::CallEvent(event)),
            ..
        }) => {
            crate::calls::apply_event(db, &event)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Contacts(contacts)),
            ..
        }) => {
            if let Some(pointer) = &contacts.blob {
                crate::contacts::note_file(db, pointer)?;
            }
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::MessageRequestResponse(response)),
            ..
        }) => {
            conversation::apply_request_response(db, &response)?;
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::ViewOnceOpen(open)),
            ..
        }) => {
            if let (Some(sender), Some(at)) = (open.sender_aci, open.timestamp) {
                crate::attachments::opened_elsewhere(db, &sender, at)?;
            }
            Ok(Outcome::Nothing)
        }
        ContentBody::SynchronizeMessage(SyncMessage { viewed, .. }) if !viewed.is_empty() => {
            for viewed in viewed {
                if let (Some(sender), Some(at)) = (viewed.sender_aci, viewed.timestamp) {
                    crate::attachments::played_elsewhere(db, &sender, at)?;
                }
            }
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

/// What a message says about the brief of a voice message by the same person.
/// Returns whether the message is a visible summary, which is folded into the
/// voice message: no row of its own, no unread, no notice.
fn apply_brief(
    db: &Db,
    chat: &ChatId,
    sender: &ServiceId,
    sent_at: u64,
    server_at: u64,
    message: &DataMessage,
    data: &FlimData,
) -> Result<bool> {
    let who = sender.service_id_string();
    if data.brief_expected {
        crate::briefs::expect(db, chat, &who, sent_at, server_at, messages::now())?;
    }
    if let Some(none) = &data.no_brief {
        crate::briefs::none_coming(db, chat, &who, none.target)?;
    }
    let Some(brief) = &data.brief else {
        return Ok(false);
    };
    // Believed only from the person whose voice message it is: a visible reply
    // must be to their own, and a hidden one has nothing else in it.
    let hidden =
        message.body.as_deref().is_none_or(str::is_empty) && message.attachments.is_empty();
    let reply_to_own = message.quote.as_ref().is_some_and(|quote| {
        quote.id == Some(brief.target) && quote.author_aci.as_deref() == Some(who.as_str())
    });
    if hidden || reply_to_own {
        crate::briefs::from_sender(db, chat, &who, brief)?;
    }
    Ok(reply_to_own && !hidden)
}

fn group_of(message: &DataMessage) -> Option<ChatId> {
    let key = message.group_v2.as_ref()?.master_key.as_deref()?;
    Some(ChatId::Group(key.try_into().ok()?))
}
