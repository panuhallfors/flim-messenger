// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Sending text and hidden messages.

use libsignal_protocol::ServiceId;
use libsignal_service::{
    content::{ContentBody, DataMessage, GroupContextV2},
    proto::EditMessage,
    sender::MessageSenderError,
};
use prost::Message;

use crate::{
    Error, Result,
    client::Client,
    flim_data::{FlimData, MAX_SIZE},
    groups,
    link_preview::Preview,
    messages::{self, ChatId, MessageKind, MessageState, Quote, StoredMessage},
};

pub use crate::messages::now;

/// What to send: a message, or a new text for one sent earlier.
enum Payload {
    Message(DataMessage),
    Edit { target: u64, message: DataMessage },
}

/// Writes a message and sends it. The message is kept first, so that one
/// written without a connection stays, and goes when [`send_pending`] is
/// called with a connection (decision 012).
pub async fn send_text(client: &mut Client, chat: &ChatId, text: &str) -> Result<()> {
    write_text(client, chat, text, None, None)?;
    send_pending(client).await
}

/// Keeps a text message to send, with the message it replies to, if any.
/// Returns the stored message: sending, until [`send_pending`] has sent it.
pub fn write_text(
    client: &Client,
    chat: &ChatId,
    text: &str,
    reply_to: Option<i64>,
    preview: Option<Preview>,
) -> Result<StoredMessage> {
    if text.is_empty() {
        return Err(Error::Invalid("empty message"));
    }
    // The group's rules decide, so that nothing is sent that Signal would refuse.
    if let ChatId::Group(_) = chat
        && let Some(group) = crate::group_state::load(&client.db, chat)?
        && !crate::group_state::permissions(&group, &client.own_service_id().service_id_string())
            .can_send
    {
        return Err(Error::Invalid(
            "the group's rules do not allow writing here",
        ));
    }
    let quote = match reply_to {
        Some(id) => {
            let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
            if target.deleted
                || target.kind == MessageKind::Event
                || target.state == MessageState::Failed
            {
                return Err(Error::Invalid("this message cannot be replied to"));
            }
            Some(Quote {
                author: target.sender,
                sent_at: target.sent_at,
                body: target.body,
            })
        }
        None => None,
    };
    let (timer, _) = messages::expire_timer(&client.db, chat)?;
    let sent_at = unused_time(client, chat)?;
    let mut stored = StoredMessage {
        id: 0,
        chat_id: chat.to_text(),
        sender: client.own_service_id().service_id_string(),
        sent_at,
        received_at: sent_at,
        outgoing: true,
        kind: MessageKind::Text,
        body: text.to_owned(),
        expires_in: timer,
        expire_start: (timer > 0).then_some(sent_at),
        state: MessageState::Sending,
        quote,
        preview,
        edited: false,
        deleted: false,
        read: true,
    };
    stored.id = messages::insert(&client.db, &stored, None)?
        .ok_or(Error::Invalid("message already written"))?;
    Ok(stored)
}

/// A time for a new message that no message of the user's in the chat has.
fn unused_time(client: &Client, chat: &ChatId) -> Result<u64> {
    let own = client.own_service_id().service_id_string();
    let mut at = now();
    while messages::find(&client.db, &chat.to_text(), &own, at)?.is_some() {
        at += 1;
    }
    Ok(at)
}

/// How long a message is tried again after the connection failed (decision
/// 012), in milliseconds.
const RETRY_FOR: u64 = 24 * 60 * 60 * 1000;

/// Sends the messages that are waiting, oldest first. A connection problem
/// leaves them waiting, for up to a day; any other refusal marks one as not
/// sent, and the next ones are still tried.
pub async fn send_pending(client: &mut Client) -> Result<()> {
    let mut held_back = false;
    for message in messages::sending(&client.db)? {
        let chat = ChatId::parse(&message.chat_id)?;
        // A verified person whose number changed needs a confirmation first.
        if crate::safety::needs_confirmation(&client.db, &chat)? {
            held_back = true;
            continue;
        }
        let data = DataMessage {
            body: Some(message.body.clone()),
            quote: message.quote.as_ref().map(|quote| {
                libsignal_service::proto::data_message::Quote {
                    id: Some(quote.sent_at),
                    author_aci: Some(quote.author.clone()),
                    text: Some(quote.body.clone()),
                    r#type: Some(
                        libsignal_service::proto::data_message::quote::Type::Normal as i32,
                    ),
                    ..Default::default()
                }
            }),
            preview: message
                .preview
                .iter()
                .map(|preview| libsignal_service::proto::Preview {
                    url: Some(preview.url.clone()),
                    title: Some(preview.title.clone()),
                    description: Some(preview.description.clone()),
                    ..Default::default()
                })
                .collect(),
            profile_key: Some(client.account.profile_key.to_vec()),
            flim_data: Some(FlimData::new().encode_to_vec()),
            ..DataMessage::default()
        };
        match deliver(client, &chat, Payload::Message(data), message.sent_at, true).await {
            Ok(timer) => messages::set_state(&client.db, message.id, MessageState::Sent, timer)?,
            Err(error) if error.problem() == Some(crate::Problem::Unreachable) => {
                if now().saturating_sub(message.sent_at) > RETRY_FOR {
                    messages::set_state(
                        &client.db,
                        message.id,
                        MessageState::Failed,
                        message.expires_in,
                    )?;
                }
                return Err(error);
            }
            Err(error) => {
                tracing::warn!(kind = ?std::mem::discriminant(&error), "message not sent");
                messages::set_state(
                    &client.db,
                    message.id,
                    MessageState::Failed,
                    message.expires_in,
                )?;
            }
        }
    }
    if held_back {
        return Err(Error::SafetyNumberChanged);
    }
    Ok(())
}

/// Makes a message that was not sent wait to be sent again.
pub fn retry(client: &Client, id: i64) -> Result<()> {
    messages::retry(&client.db, id)
}

/// Reacts to a message with an emoji, or takes the reaction back (`None`).
pub async fn send_reaction(client: &mut Client, id: i64, emoji: Option<&str>) -> Result<()> {
    let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if target.deleted || target.kind == MessageKind::Event || target.state == MessageState::Sending
    {
        return Err(Error::Invalid("this message cannot be reacted to"));
    }
    let chat = ChatId::parse(&target.chat_id)?;
    let own = client.own_service_id();
    let at = now();
    // A reaction to "the same" emoji again takes it back.
    let current = messages::reactions(&client.db, &target)?
        .into_iter()
        .find(|reaction| reaction.reactor == own.service_id_string())
        .map(|reaction| reaction.emoji);
    let emoji = emoji.filter(|emoji| Some(*emoji) != current.as_deref());
    let removing = emoji.is_none();
    let Some(shown) = emoji.map(str::to_owned).or(current) else {
        return Ok(());
    };
    let data = DataMessage {
        reaction: Some(libsignal_service::proto::data_message::Reaction {
            emoji: Some(shown),
            remove: Some(removing),
            target_author_aci: Some(target.sender.clone()),
            target_sent_timestamp: Some(target.sent_at),
            ..Default::default()
        }),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(client, &chat, Payload::Message(data), at, false).await?;
    crate::conversation::react(
        &client.db,
        &chat,
        &own.service_id_string(),
        &target.sender,
        target.sent_at,
        emoji,
        at,
    )
}

/// Replaces the text of one of the user's own messages.
pub async fn send_edit(client: &mut Client, id: i64, text: &str) -> Result<()> {
    let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if !target.outgoing
        || target.deleted
        || target.kind != MessageKind::Text
        || target.state == MessageState::Sending
        || target.state == MessageState::Failed
        || text.is_empty()
    {
        return Err(Error::Invalid("this message cannot be edited"));
    }
    let chat = ChatId::parse(&target.chat_id)?;
    let data = DataMessage {
        body: Some(text.to_owned()),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(
        client,
        &chat,
        Payload::Edit {
            target: target.sent_at,
            message: data.clone(),
        },
        now(),
        true,
    )
    .await?;
    crate::conversation::edit_stored(&client.db, &target, text)
}

/// Takes one of the user's own messages back from everyone.
pub async fn send_delete_for_everyone(client: &mut Client, id: i64) -> Result<()> {
    let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if !target.outgoing || target.state == MessageState::Sending {
        return Err(Error::Invalid(
            "this message cannot be deleted for everyone",
        ));
    }
    let chat = ChatId::parse(&target.chat_id)?;
    if target.state != MessageState::Failed {
        let data = DataMessage {
            delete: Some(libsignal_service::proto::data_message::Delete {
                target_sent_timestamp: Some(target.sent_at),
            }),
            profile_key: Some(client.account.profile_key.to_vec()),
            ..DataMessage::default()
        };
        deliver(client, &chat, Payload::Message(data), now(), true).await?;
    }
    crate::conversation::delete_for_everyone(&client.db, &chat, &target.sender, target.sent_at)
}

/// Adds what every message of the chat carries and sends it. Returns the timer
/// that was sent.
async fn deliver(
    client: &mut Client,
    chat: &ChatId,
    payload: Payload,
    timestamp: u64,
    urgent: bool,
) -> Result<u32> {
    let (timer, version) = messages::expire_timer(&client.db, chat)?;
    let (mut message, edit_of) = match payload {
        Payload::Message(message) => (message, None),
        Payload::Edit { target, message } => (message, Some(target)),
    };
    message.timestamp = Some(timestamp);
    message.required_protocol_version = Some(0);
    // Repeated as it is, so that no app reads the message as a change. A
    // message that is a change carries the new timer.
    if message.flags != Some(2) {
        message.expire_timer = Some(timer);
        message.expire_timer_version = Some(version);
    }

    let mut sent_timer = timer;
    let wrap = |message: DataMessage| -> ContentBody {
        match edit_of {
            Some(target) => ContentBody::EditMessage(EditMessage {
                target_sent_timestamp: Some(target),
                data_message: Some(message),
            }),
            None => ContentBody::DataMessage(message),
        }
    };
    match chat {
        ChatId::Contact(recipient) => {
            let mut sender = client.sender().await?;
            sender.set_urgent(urgent);
            sender
                .send_message(recipient, None, wrap(message), timestamp, false, false)
                .await?;
        }
        ChatId::Group(master_key) => {
            let group = groups::fetch(client, master_key).await?;
            message.expire_timer = group.disappearing_messages_timer.map(|t| t.duration);
            sent_timer = message.expire_timer.unwrap_or(0);
            message.expire_timer_version = None;
            message.group_v2 = Some(GroupContextV2 {
                master_key: Some(master_key.to_vec()),
                revision: Some(group.version),
                group_change: None,
            });
            let own = client.own_service_id();
            let recipients: Vec<_> = group
                .members
                .iter()
                .map(|member| ServiceId::from(member.aci))
                .filter(|id| *id != own)
                .map(|id| (id, None, false))
                .collect();
            let mut sender = client.sender().await?;
            sender.set_urgent(urgent);
            for result in sender
                .send_message_to_group(recipients, wrap(message), timestamp, false)
                .await
            {
                match result {
                    // A member who has left Signal.
                    Ok(_) | Err(MessageSenderError::NotFound { .. }) => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }
    }
    Ok(sent_timer)
}

/// Sends a message with nothing to display (decision 021).
pub async fn send_hidden(client: &mut Client, chat: &ChatId) -> Result<()> {
    let data = FlimData::new().encode_to_vec();
    send_hidden_field(client, chat, data).await
}

/// Sends hidden messages of growing size, to find what Signal accepts. Returns
/// each size in KiB with whether it was accepted, up to the first refusal.
pub async fn probe_sizes(
    client: &mut Client,
    chat: &ChatId,
) -> Result<Vec<(usize, Option<Error>)>> {
    let mut results = Vec::new();
    for kib in [MAX_SIZE / 1024, 64, 96, 128, 192, 256] {
        // Field 100 is unknown to every Flim, so it is skipped.
        let mut data = FlimData::new().encode_to_vec();
        prost::encoding::bytes::encode(100, &vec![0_u8; kib * 1024], &mut data);
        let refused = send_hidden_field(client, chat, data).await.err();
        let stop = refused.is_some();
        results.push((kib, refused));
        if stop {
            break;
        }
    }
    Ok(results)
}

async fn send_hidden_field(client: &mut Client, chat: &ChatId, data: Vec<u8>) -> Result<()> {
    let message = DataMessage {
        flim_data: Some(data),
        ..DataMessage::default()
    };
    // Not urgent, so Signal does not wake phones for it.
    deliver(client, chat, Payload::Message(message), now(), false).await?;
    Ok(())
}

/// Marks what the user has read in a chat, up to a message's time, and tells
/// the user's other devices, so that they show it as read and start the timers
/// of disappearing messages (decisions 009 and 012). Read receipts to the
/// sender are not sent here: they depend on settings and on the chat having
/// been accepted (decisions 015 and 019).
pub async fn mark_read(client: &mut Client, chat: &ChatId, up_to: u64) -> Result<()> {
    let unread = messages::mark_read(&client.db, chat, up_to, now())?;
    if unread.is_empty() {
        return Ok(());
    }
    let read: Vec<_> = unread
        .into_iter()
        .map(
            |(sender, sent_at)| libsignal_service::proto::sync_message::Read {
                sender_aci: Some(sender),
                timestamp: Some(sent_at),
                ..Default::default()
            },
        )
        .collect();
    client
        .sender()
        .await?
        .send_sync_message(libsignal_service::content::SyncMessage {
            read,
            ..libsignal_service::content::SyncMessage::with_padding(&mut rand::rng())
        })
        .await?;
    Ok(())
}

/// Sets how long messages last in a chat with one person; 0 turns it off. A
/// group's timer is a change to the group (decision 014).
pub async fn set_timer(client: &mut Client, chat: &ChatId, seconds: u32) -> Result<()> {
    if matches!(chat, ChatId::Group(_)) {
        return Err(Error::Invalid("a group's timer is changed with the group"));
    }
    let (current, version) = messages::expire_timer(&client.db, chat)?;
    if current == seconds {
        return Ok(());
    }
    let version = version + 1;
    let at = now();
    let message = DataMessage {
        flags: Some(2),
        expire_timer: Some(seconds),
        expire_timer_version: Some(version),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(client, chat, Payload::Message(message), at, true).await?;
    crate::conversation::timer_set(
        &client.db,
        chat,
        &client.own_service_id(),
        at,
        seconds,
        version,
    )
}
