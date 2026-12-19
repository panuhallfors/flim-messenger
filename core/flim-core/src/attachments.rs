// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Photos, videos, files and voice messages (decisions 016 and 017): what
//! arrives, fetching and decrypting it, keeping the files, and what is shared
//! in a chat.

use std::path::{Path, PathBuf};

use futures::io::AsyncReadExt;
use libsignal_service::{attachment_cipher::decrypt_in_place, proto::AttachmentPointer};
use prost::Message;
use rusqlite::params;
use serde::Deserialize;

use crate::{Error, Result, client::Client, db::Db, messages::ChatId};

/// The most that is read into memory in one go.
pub const MAX_IN_MEMORY: u64 = 64 * 1024 * 1024;

/// Where an attachment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AttachmentState {
    /// Not on the phone yet, or not sent yet.
    Waiting,
    Present,
    Failed,
}

impl AttachmentState {
    fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Waiting,
            1 => Self::Present,
            _ => Self::Failed,
        }
    }
}

/// What the app needs to show one: the file is in the files folder under
/// `path` once the state is `Present`.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Attachment {
    pub id: i64,
    pub content_type: String,
    pub file_name: Option<String>,
    pub size: u64,
    pub voice_message: bool,
    pub gif: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub caption: Option<String>,
    pub state: AttachmentState,
    /// A voice message that has been listened to.
    pub played: bool,
}

#[derive(Deserialize)]
pub(crate) struct Row {
    id: i64,
    content_type: String,
    file_name: Option<String>,
    size: u64,
    flags: u32,
    width: Option<u32>,
    height: Option<u32>,
    caption: Option<String>,
    state: u8,
    played: u8,
}

impl From<Row> for Attachment {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            content_type: row.content_type,
            file_name: row.file_name,
            size: row.size,
            voice_message: row.flags & VOICE_MESSAGE != 0,
            gif: row.flags & GIF != 0,
            width: row.width,
            height: row.height,
            caption: row.caption,
            state: AttachmentState::from_code(row.state),
            played: row.played != 0,
        }
    }
}

pub(crate) const VOICE_MESSAGE: u32 = 1;
const GIF: u32 = 8;

pub(crate) fn parse_listed(json: &str) -> Vec<Attachment> {
    serde_json::from_str::<Vec<Row>>(json)
        .unwrap_or_default()
        .into_iter()
        .map(Attachment::from)
        .collect()
}

/// Keeps the files of a message that arrived: what to fetch them with.
pub(crate) fn note_received(
    db: &Db,
    message_id: i64,
    pointers: &[AttachmentPointer],
) -> Result<()> {
    for (position, pointer) in pointers.iter().enumerate() {
        db.run(|c| {
            c.execute(
                "INSERT INTO attachments
                 (message_id, position, content_type, file_name, size, flags, width, height,
                  caption, pointer)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    message_id,
                    position as i64,
                    pointer
                        .content_type
                        .clone()
                        .unwrap_or_else(|| "application/octet-stream".into()),
                    pointer.file_name,
                    pointer.size.unwrap_or(0),
                    pointer.flags.unwrap_or(0),
                    pointer.width,
                    pointer.height,
                    pointer.caption,
                    pointer.encode_to_vec(),
                ],
            )
        })?;
    }
    Ok(())
}

/// Whether a file is fetched without the user asking (decision 016): on
/// Wi-Fi everything that fits, on a mobile network photos only.
pub fn fetched_by_itself(content_type: &str, size: u64, on_wifi: bool) -> bool {
    const MOBILE_LIMIT: u64 = 10 * 1024 * 1024;
    if size > MAX_IN_MEMORY {
        return false;
    }
    on_wifi || (content_type.starts_with("image/") && size <= MOBILE_LIMIT)
}

/// The folder files are kept in.
pub fn folder(directory: &Path) -> PathBuf {
    directory.join("files")
}

fn fresh_name() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

/// Fetches and decrypts a file with its pointer. Whatever Signal's file server
/// sends that does not match its MAC is an error.
pub async fn download_pointer(client: &mut Client, pointer: &AttachmentPointer) -> Result<Vec<u8>> {
    let key: [u8; 64] = pointer
        .key
        .as_deref()
        .and_then(|key| key.try_into().ok())
        .ok_or(Error::Invalid("attachment key"))?;
    if pointer
        .size
        .is_some_and(|size| u64::from(size) > MAX_IN_MEMORY)
    {
        return Err(Error::Invalid("attachment too large"));
    }
    let mut stream = client
        .push_service
        .get_attachment(pointer)
        .await?
        .stream
        .take(MAX_IN_MEMORY + 1);
    let mut bytes = Vec::new();
    stream
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| Error::Invalid("attachment download"))?;
    if bytes.len() as u64 > MAX_IN_MEMORY {
        return Err(Error::Invalid("attachment too large"));
    }
    decrypt_in_place(key, &mut bytes).map_err(|_| Error::Invalid("attachment MAC"))?;
    if let Some(size) = pointer.size {
        bytes.truncate(size as usize);
    }
    Ok(bytes)
}

/// The contacts file and others that are not a message's: fetched at once.
pub async fn download(client: &mut Client, pointer: &AttachmentPointer) -> Result<Vec<u8>> {
    download_pointer(client, pointer).await
}

fn pointer_of(db: &Db, id: i64) -> Result<Option<(AttachmentPointer, ChatId)>> {
    let row: Option<(Option<Vec<u8>>, String)> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT a.pointer, m.chat_id FROM attachments a JOIN messages m ON m.id = a.message_id
             WHERE a.id = ?1 AND a.state != 1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ))
    })?;
    let Some((Some(bytes), chat)) = row else {
        return Ok(None);
    };
    Ok(Some((
        AttachmentPointer::decode(bytes.as_slice()).map_err(|_| Error::Invalid("attachment"))?,
        ChatId::parse(&chat)?,
    )))
}

/// Fetches one attachment onto the phone. Nothing is fetched for a message
/// request that has not been accepted (decision 015).
pub async fn fetch(client: &mut Client, files: &Path, id: i64) -> Result<()> {
    let Some((pointer, chat)) = pointer_of(&client.db, id)? else {
        return Ok(());
    };
    if crate::chats::is_request(&client.db, &chat)? {
        return Err(Error::NotAllowed);
    }
    match download_pointer(client, &pointer).await {
        Ok(bytes) => {
            std::fs::create_dir_all(files)?;
            let name = fresh_name();
            write_private(&files.join(&name), &bytes)?;
            client.db.run(|c| {
                c.execute(
                    "UPDATE attachments SET state = 1, path = ?1, pointer = NULL WHERE id = ?2",
                    params![name, id],
                )
            })?;
            Ok(())
        }
        Err(error) => {
            // A network problem is tried again; anything else is final.
            if error.problem() != Some(crate::Problem::Unreachable) {
                client
                    .db
                    .run(|c| c.execute("UPDATE attachments SET state = 2 WHERE id = ?1", [id]))?;
            }
            Err(error)
        }
    }
}

/// Fetches what may be fetched by itself, in chats that are not requests.
pub async fn fetch_automatically(
    client: &mut Client,
    files: &Path,
    on_wifi: bool,
) -> Result<usize> {
    let waiting: Vec<(i64, String, u64)> = client.db.run(|c| {
        c.prepare(
            "SELECT a.id, a.content_type, a.size FROM attachments a
             JOIN messages m ON m.id = a.message_id
             JOIN chats ON chats.id = m.chat_id AND chats.accepted
             WHERE a.state = 0 AND a.pointer IS NOT NULL AND NOT m.outgoing ORDER BY a.id",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as u64))
        })?
        .collect()
    })?;
    let mut fetched = 0;
    for (id, content_type, size) in waiting {
        if fetched_by_itself(&content_type, size, on_wifi) && fetch(client, files, id).await.is_ok()
        {
            fetched += 1;
        }
    }
    Ok(fetched)
}

/// The path of a file that is on the phone.
pub fn path_of(db: &Db, files: &Path, id: i64) -> Result<Option<PathBuf>> {
    let name: Option<Option<String>> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT path FROM attachments WHERE id = ?1 AND state = 1",
            [id],
            |row| row.get(0),
        ))
    })?;
    Ok(name.flatten().map(|name| files.join(name)))
}

/// Keeps a file that was made here, such as a photo to send, in the files
/// folder, and returns the name it has there.
pub fn keep(files: &Path, bytes: &[u8]) -> Result<String> {
    std::fs::create_dir_all(files)?;
    let name = fresh_name();
    write_private(&files.join(&name), bytes)?;
    Ok(name)
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

/// Removes the files that no message holds any more: those of messages that
/// expired, were deleted or whose chat was deleted. Returns how many went.
pub fn sweep(db: &Db, files: &Path) -> Result<usize> {
    let Ok(entries) = std::fs::read_dir(files) else {
        return Ok(0);
    };
    let kept: std::collections::HashSet<String> = db.run(|c| {
        c.prepare("SELECT path FROM attachments WHERE path IS NOT NULL")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()
    })?;
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !kept.contains(&name) && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// What kind of shared thing a chat's "everything shared" lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SharedKind {
    /// Photos and videos.
    Media,
    Files,
    Links,
}

/// What a chat has shared, newest first. Voice messages are found by search,
/// and what is view-once is not listed (decision 016).
pub fn shared(
    db: &Db,
    chat: &ChatId,
    kind: SharedKind,
    limit: u32,
) -> Result<Vec<crate::messages::StoredMessage>> {
    let filter = match kind {
        SharedKind::Media => {
            "EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = messages.id
             AND a.flags & 1 = 0 AND (a.content_type LIKE 'image/%' OR a.content_type LIKE 'video/%'))"
        }
        SharedKind::Files => {
            "EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = messages.id
             AND a.flags & 1 = 0 AND a.content_type NOT LIKE 'image/%' AND a.content_type NOT LIKE 'video/%')"
        }
        SharedKind::Links => "preview_url IS NOT NULL",
    };
    let ids: Vec<i64> = db.run(|c| {
        c.prepare(&format!(
            "SELECT id FROM messages WHERE chat_id = ?1 AND NOT view_once AND NOT deleted AND {filter}
             ORDER BY sent_at DESC, id DESC LIMIT ?2"
        ))?
        .query_map(params![chat.to_text(), limit], |row| row.get(0))?
        .collect()
    })?;
    ids.into_iter()
        .filter_map(|id| crate::messages::get(db, id).transpose())
        .collect()
}

/// A file waiting to be sent: where it is kept and how to describe it.
pub(crate) struct Outgoing {
    pub id: i64,
    pub name: String,
    pub content_type: String,
    pub file_name: Option<String>,
    pub flags: u32,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// The files of a message that have not been uploaded.
pub(crate) fn to_upload(db: &Db, message_id: i64) -> Result<Vec<Outgoing>> {
    Ok(db.run(|c| {
        c.prepare(
            "SELECT id, path, content_type, file_name, flags, width, height FROM attachments
             WHERE message_id = ?1 AND pointer IS NULL AND path IS NOT NULL ORDER BY position",
        )?
        .query_map([message_id], |row| {
            Ok(Outgoing {
                id: row.get(0)?,
                name: row.get(1)?,
                content_type: row.get(2)?,
                file_name: row.get(3)?,
                flags: row.get(4)?,
                width: row.get(5)?,
                height: row.get(6)?,
            })
        })?
        .collect()
    })?)
}

pub(crate) fn uploaded(db: &Db, id: i64, pointer: &AttachmentPointer) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE attachments SET pointer = ?1 WHERE id = ?2",
            params![pointer.encode_to_vec(), id],
        )
    })?;
    Ok(())
}

/// What the recipients are given for a message's files.
pub(crate) fn pointers_of(db: &Db, message_id: i64) -> Result<Vec<AttachmentPointer>> {
    let rows: Vec<Vec<u8>> = db.run(|c| {
        c.prepare("SELECT pointer FROM attachments WHERE message_id = ?1 AND pointer IS NOT NULL ORDER BY position")?
            .query_map([message_id], |row| row.get(0))?
            .collect()
    })?;
    rows.iter()
        .map(|bytes| {
            AttachmentPointer::decode(bytes.as_slice()).map_err(|_| Error::Invalid("attachment"))
        })
        .collect()
}

/// A file made here: kept on the phone, and waiting to be uploaded.
pub(crate) fn add_local(
    db: &Db,
    message_id: i64,
    position: usize,
    name: &str,
    file: &crate::send::OutgoingFile,
    size: usize,
) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO attachments
             (message_id, position, content_type, file_name, size, flags, width, height, path, state)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1)",
            params![
                message_id,
                position as i64,
                file.content_type,
                file.file_name,
                size as i64,
                if file.voice_message { VOICE_MESSAGE } else { 0 },
                file.width,
                file.height,
                name,
            ],
        )
    })?;
    Ok(())
}

/// A voice message was listened to, here or on another device.
pub fn mark_played(db: &Db, id: i64) -> Result<Option<(String, u64)>> {
    let message: Option<(String, i64)> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT m.sender, m.sent_at FROM attachments a JOIN messages m ON m.id = a.message_id
             WHERE a.id = ?1 AND NOT a.played AND NOT m.outgoing",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ))
    })?;
    db.run(|c| c.execute("UPDATE attachments SET played = 1 WHERE id = ?1", [id]))?;
    Ok(message.map(|(sender, at)| (sender, at as u64)))
}

/// Another device of the user's listened to the voice messages of a message.
pub(crate) fn played_elsewhere(db: &Db, sender: &str, sent_at: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE attachments SET played = 1 WHERE message_id IN
             (SELECT id FROM messages WHERE sender = ?1 AND sent_at = ?2)",
            params![sender, sent_at as i64],
        )
    })?;
    Ok(())
}

/// The user opens a view-once message: it can be seen now, and not again.
/// Returns the attachments' ids.
pub fn open_view_once(db: &Db, message_id: i64) -> Result<Vec<i64>> {
    let changed = db.run(|c| {
        c.execute(
            "UPDATE messages SET view_once = 2 WHERE id = ?1 AND view_once = 1",
            [message_id],
        )
    })?;
    if changed == 0 {
        return Err(Error::NotAllowed);
    }
    Ok(db.run(|c| {
        c.prepare("SELECT id FROM attachments WHERE message_id = ?1 ORDER BY position")?
            .query_map([message_id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()
    })?)
}

/// What has been opened is gone: its files, its text, and what it held. Returns
/// what the user's other devices are to be told: who sent it, and when.
pub fn finish_view_once(db: &Db, files: &Path, message_id: i64) -> Result<Option<(String, u64)>> {
    let message: Option<(String, i64, bool)> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT sender, sent_at, outgoing FROM messages WHERE id = ?1 AND view_once = 2",
            [message_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ))
    })?;
    let Some((sender, sent_at, outgoing)) = message else {
        return Ok(None);
    };
    remove_view_once(db, files, message_id)?;
    Ok((!outgoing).then_some((sender, sent_at as u64)))
}

fn remove_view_once_rows(db: &Db, message_id: i64) -> Result<()> {
    db.atomically(|c| {
        c.execute(
            "DELETE FROM attachments WHERE message_id = ?1",
            [message_id],
        )?;
        c.execute(
            "UPDATE messages SET deleted = 1, body = '', original = NULL, quote_author = NULL,
             quote_sent_at = NULL, quote_body = NULL, preview_url = NULL, preview_title = NULL,
             preview_description = NULL, view_once = 0 WHERE id = ?1",
            [message_id],
        )
    })?;
    Ok(())
}

fn remove_view_once(db: &Db, files: &Path, message_id: i64) -> Result<()> {
    remove_view_once_rows(db, message_id)?;
    sweep(db, files)?;
    Ok(())
}

/// Another device of the user's opened a view-once message: it goes here too.
/// The files go at the next sweep.
pub(crate) fn opened_elsewhere(db: &Db, sender: &str, sent_at: u64) -> Result<()> {
    let id: Option<i64> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT id FROM messages WHERE sender = ?1 AND sent_at = ?2 AND view_once > 0",
            params![sender, sent_at as i64],
            |row| row.get(0),
        ))
    })?;
    if let Some(id) = id {
        remove_view_once_rows(db, id)?;
    }
    Ok(())
}

/// What was opened and not finished, because the app stopped in between, is
/// finished now: it is never seen twice. Run when the app starts.
pub fn finish_interrupted(db: &Db, files: &Path) -> Result<()> {
    let ids: Vec<i64> = db.run(|c| {
        c.prepare("SELECT id FROM messages WHERE view_once = 2")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?;
    for id in ids {
        remove_view_once(db, files, id)?;
    }
    Ok(())
}
