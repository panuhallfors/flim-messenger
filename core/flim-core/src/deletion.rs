// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Deleting a message or a chat for the user only (decisions 010 and 012):
//! it goes from this phone, and the user's other devices are told, so that it
//! goes from them too. Nobody else is told.

use libsignal_service::{
    content::SyncMessage,
    proto::{
        AddressableMessage, ConversationIdentifier,
        sync_message::{
            self as sync_message, DeleteForMe,
            delete_for_me::{ConversationDelete, MessageDeletes},
        },
    },
};
use rusqlite::params;

use crate::{
    Result,
    client::Client,
    db::Db,
    groups,
    messages::{self, ChatId},
};

/// Removes a message from this phone, and keeps that to tell the other devices.
/// The files it held go at the next sweep.
pub fn delete_message(db: &Db, id: i64) -> Result<()> {
    let Some(message) = messages::get(db, id)? else {
        return Ok(());
    };
    db.atomically(|c| {
        c.execute(
            "DELETE FROM reactions WHERE chat_id = ?1 AND target_author = ?2 AND target_sent_at = ?3",
            params![message.chat_id, message.sender, message.sent_at as i64],
        )?;
        c.execute("DELETE FROM messages WHERE id = ?1", [id])?;
        c.execute(
            "INSERT OR IGNORE INTO unsent_deletes (chat_id, sender, sent_at) VALUES (?1, ?2, ?3)",
            params![message.chat_id, message.sender, message.sent_at as i64],
        )
    })?;
    Ok(())
}

/// Removes a chat's messages from this phone, and keeps that to tell the other
/// devices. The chat is listed again when someone writes.
pub fn delete_chat(db: &Db, chat: &ChatId) -> Result<()> {
    crate::chats::delete(db, chat)?;
    db.run(|c| {
        // What is waiting to be told about single messages is covered.
        c.execute(
            "DELETE FROM unsent_deletes WHERE chat_id = ?1",
            [chat.to_text()],
        )?;
        c.execute(
            "INSERT OR IGNORE INTO unsent_deletes (chat_id, sender, sent_at) VALUES (?1, '', 0)",
            [chat.to_text()],
        )
    })?;
    Ok(())
}

fn conversation(chat: &ChatId) -> ConversationIdentifier {
    use libsignal_service::proto::conversation_identifier::Identifier;
    ConversationIdentifier {
        identifier: Some(match chat {
            ChatId::Contact(id) => Identifier::ThreadServiceId(id.service_id_string()),
            ChatId::Group(key) => Identifier::ThreadGroupId(groups::group_id(key).to_vec()),
        }),
    }
}

/// Tells the user's other devices what was deleted here.
pub async fn send(client: &mut Client) -> Result<()> {
    let unsent: Vec<(String, String, u64)> = client.db.run(|c| {
        c.prepare("SELECT chat_id, sender, sent_at FROM unsent_deletes ORDER BY chat_id, sent_at")?
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as u64))
            })?
            .collect()
    })?;
    if unsent.is_empty() {
        return Ok(());
    }
    let mut delete = DeleteForMe::default();
    for (chat_text, sender, sent_at) in &unsent {
        let chat = ChatId::parse(chat_text)?;
        if sender.is_empty() {
            delete.conversation_deletes.push(ConversationDelete {
                conversation: Some(conversation(&chat)),
                is_full_delete: Some(true),
                ..Default::default()
            });
            continue;
        }
        let message = AddressableMessage {
            author: Some(
                libsignal_service::proto::addressable_message::Author::AuthorServiceId(
                    sender.clone(),
                ),
            ),
            sent_timestamp: Some(*sent_at),
        };
        match delete
            .message_deletes
            .iter_mut()
            .find(|d| d.conversation == Some(conversation(&chat)))
        {
            Some(deletes) => deletes.messages.push(message),
            None => delete.message_deletes.push(MessageDeletes {
                conversation: Some(conversation(&chat)),
                messages: vec![message],
            }),
        }
    }
    client
        .sender()
        .await?
        .send_sync_message(SyncMessage {
            content: Some(sync_message::Content::DeleteForMe(delete)),
            ..SyncMessage::with_padding(&mut rand::rng())
        })
        .await?;
    client.db.atomically(|c| {
        for (chat, sender, sent_at) in &unsent {
            c.execute(
                "DELETE FROM unsent_deletes WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3",
                params![chat, sender, *sent_at as i64],
            )?;
        }
        Ok(())
    })?;
    Ok(())
}

/// The chat a conversation identifier names, if Flim has one.
fn chat_of(db: &Db, conversation: &ConversationIdentifier) -> Result<Option<ChatId>> {
    use libsignal_service::proto::conversation_identifier::Identifier;
    Ok(match conversation.identifier.as_ref() {
        Some(Identifier::ThreadServiceId(id)) => {
            libsignal_protocol::ServiceId::parse_from_service_id_string(id).map(ChatId::Contact)
        }
        Some(Identifier::ThreadGroupId(id)) => groups::chat_of_group_id(db, id)?,
        _ => None,
    })
}

/// Applies what another device of the user deleted for them. What is deleted
/// here is not told again.
pub(crate) fn apply(db: &Db, delete: DeleteForMe) -> Result<()> {
    for deletes in delete.message_deletes {
        let Some(chat) = deletes
            .conversation
            .as_ref()
            .map(|c| chat_of(db, c))
            .transpose()?
            .flatten()
        else {
            continue;
        };
        for message in deletes.messages {
            let (
                Some(sent_at),
                Some(libsignal_service::proto::addressable_message::Author::AuthorServiceId(
                    author,
                )),
            ) = (message.sent_timestamp, message.author)
            else {
                continue;
            };
            if let Some(found) = messages::find(db, &chat.to_text(), &author, sent_at)? {
                db.atomically(|c| {
                    c.execute(
                        "DELETE FROM reactions WHERE chat_id = ?1 AND target_author = ?2 AND target_sent_at = ?3",
                        params![found.chat_id, found.sender, found.sent_at as i64],
                    )?;
                    c.execute("DELETE FROM messages WHERE id = ?1", [found.id])
                })?;
            }
        }
    }
    for deletes in delete.conversation_deletes {
        let Some(chat) = deletes
            .conversation
            .as_ref()
            .map(|c| chat_of(db, c))
            .transpose()?
            .flatten()
        else {
            continue;
        };
        if deletes.is_full_delete == Some(true) {
            crate::chats::delete(db, &chat)?;
            continue;
        }
        // Not all of it: what came in up to the newest of those named. The
        // order is the one here, since the other device's clocks may be wrong.
        let mut newest = None;
        for named in &deletes.most_recent_messages {
            let (
                Some(sent_at),
                Some(libsignal_service::proto::addressable_message::Author::AuthorServiceId(
                    author,
                )),
            ) = (named.sent_timestamp, named.author.as_ref())
            else {
                continue;
            };
            if let Some(found) = messages::find(db, &chat.to_text(), author, sent_at)? {
                newest = newest.max(Some(found.id));
            }
        }
        // None of them is known here: nothing says how far to go.
        if let Some(newest) = newest {
            db.atomically(|c| {
                c.execute(
                    "DELETE FROM reactions WHERE chat_id = ?1 AND (target_author, target_sent_at) IN
                     (SELECT sender, sent_at FROM messages WHERE chat_id = ?1 AND id <= ?2)",
                    params![chat.to_text(), newest],
                )?;
                c.execute(
                    "DELETE FROM messages WHERE chat_id = ?1 AND id <= ?2",
                    params![chat.to_text(), newest],
                )
            })?;
        }
    }
    Ok(())
}
