// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Sending text and hidden messages.

use libsignal_protocol::ServiceId;
use libsignal_service::{
    content::{DataMessage, GroupContextV2},
    sender::MessageSenderError,
};
use prost::Message;

use crate::{
    Error, Result,
    client::Client,
    flim_data::{FlimData, MAX_SIZE},
    groups,
    messages::{self, ChatId, MessageKind, StoredMessage},
};

pub use crate::messages::now;

/// Sends a text message, carrying the Flim field as every visible one does.
pub async fn send_text(client: &mut Client, chat: &ChatId, text: &str) -> Result<()> {
    if text.is_empty() {
        return Err(Error::Invalid("empty message"));
    }
    let timestamp = now();
    let message = DataMessage {
        body: Some(text.to_owned()),
        profile_key: Some(client.account.profile_key.to_vec()),
        flim_data: Some(FlimData::new().encode_to_vec()),
        ..DataMessage::default()
    };
    let timer = deliver(client, chat, message, timestamp, true).await?;
    messages::insert(
        &client.db,
        &StoredMessage {
            chat_id: chat.to_text(),
            sender: client.own_service_id().service_id_string(),
            sent_at: timestamp,
            outgoing: true,
            kind: MessageKind::Text,
            body: text.to_owned(),
            expires_in: timer,
            expire_start: (timer > 0).then_some(timestamp),
        },
    )?;
    Ok(())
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
    deliver(client, chat, message, now(), false).await?;
    Ok(())
}

/// Adds what every message of the chat carries and sends it.
async fn deliver(
    client: &mut Client,
    chat: &ChatId,
    mut message: DataMessage,
    timestamp: u64,
    urgent: bool,
) -> Result<u32> {
    let (timer, version) = messages::expire_timer(&client.db, chat)?;
    message.timestamp = Some(timestamp);
    message.required_protocol_version = Some(0);
    // Repeated as it is, so that no app reads the message as a change.
    message.expire_timer = Some(timer);
    message.expire_timer_version = Some(version);

    let mut sent_timer = timer;
    match chat {
        ChatId::Contact(recipient) => {
            let mut sender = client.sender().await?;
            sender.set_urgent(urgent);
            sender
                .send_message(recipient, None, message, timestamp, false, false)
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
                .send_message_to_group(recipients, message, timestamp, false)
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
