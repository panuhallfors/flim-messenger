// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Photos, videos, files and voice messages (decisions 016 and 017): what
//! arrives, fetching and decrypting it, keeping the files, and what is shared
//! in a chat. Each file is kept encrypted with a key of its own, which is in
//! the database (decision 009).

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use futures::io::AsyncReadExt;
use libsignal_service::{
    attachment_cipher::{decrypt_in_place, encrypt_in_place},
    proto::AttachmentPointer,
    push_service::ServiceError,
};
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

/// What the app needs to show one. Its contents can be had once the state is
/// `Present`.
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
    stream.read_to_end(&mut bytes).await.map_err(Error::Io)?;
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
            let sealed = seal(bytes);
            // Together, so that a sweep does not take the file in between.
            let transaction = client.db.transaction()?;
            let name = keep(files, &sealed)?;
            let listed = client.db.run(|c| {
                c.execute(
                    "UPDATE attachments SET state = 1, path = ?1, key = ?2, pointer = NULL
                     WHERE id = ?3",
                    params![name, sealed.key, id],
                )
            })?;
            if listed == 0 {
                // The message went while its file was on the way.
                std::fs::remove_file(files.join(&name))?;
            }
            transaction.commit()
        }
        Err(error) => {
            // A network problem is tried again; anything else is final.
            if is_final(&error) {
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

/// The contents of a file that is on the phone, or `None` if it is not.
pub fn contents(db: &Db, files: &Path, id: i64) -> Result<Option<Vec<u8>>> {
    let row: Option<(String, [u8; 64])> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT path, key FROM attachments WHERE id = ?1 AND state = 1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ))
    })?;
    let Some((name, key)) = row else {
        return Ok(None);
    };
    // Not an I/O error: those are taken for problems of the connection.
    let mut bytes =
        std::fs::read(files.join(name)).map_err(|_| Error::Invalid("file on the phone"))?;
    decrypt_in_place(key, &mut bytes).map_err(|_| Error::Invalid("file on the phone"))?;
    Ok(Some(bytes))
}

/// Where the decrypted copies are, in the files folder. Each has a folder of
/// its own, named after the attachment, so that the copy can have the name the
/// file was sent with.
const OPEN: &str = "open";

/// Makes a decrypted copy for what can only read a file, such as a video
/// player. [`close_copy`] removes it, and so does the end of its message.
pub fn open_copy(db: &Db, files: &Path, id: i64) -> Result<Option<PathBuf>> {
    let Some(bytes) = contents(db, files, id)? else {
        return Ok(None);
    };
    // The message may have gone meanwhile, and then nothing would remove it.
    let transaction = db.transaction()?;
    let named: Option<(Option<String>, String)> = db.run(|c| {
        rusqlite::OptionalExtension::optional(c.query_row(
            "SELECT file_name, content_type FROM attachments WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ))
    })?;
    let Some((file_name, content_type)) = named else {
        return Ok(None);
    };
    let folder = files.join(OPEN).join(format!("{id}-{}", fresh_name()));
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(copy_name(file_name.as_deref(), &content_type));
    if let Err(error) = write_private(&path, &bytes) {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(error);
    }
    transaction.commit()?;
    Ok(Some(path))
}

/// The name a file was sent with, if it can be a file's name here. It comes
/// from the sender, so it must not lead to another folder.
fn safe_name(name: Option<&str>) -> Option<&str> {
    name.and_then(|name| Path::new(name).file_name()?.to_str())
        .filter(|name| name.len() <= 255 && !name.contains('\0'))
}

/// The name of an opened copy. Photos and videos are usually sent without a
/// name, and the system's viewers, sharing and playing need an ending that says
/// what the file is.
fn copy_name(name: Option<&str>, content_type: &str) -> String {
    if let Some(name) = safe_name(name) {
        return name.to_owned();
    }
    let ending = match content_type.to_ascii_lowercase().as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/heic" => "heic",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "audio/aac" => "aac",
        "audio/mp4" | "audio/m4a" => "m4a",
        "audio/mpeg" => "mp3",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => "",
    };
    if ending.is_empty() {
        "file".to_owned()
    } else {
        format!("file.{ending}")
    }
}

/// Removes a copy that [`open_copy`] made.
pub fn close_copy(files: &Path, path: &Path) -> Result<()> {
    let folder = path
        .parent()
        .and_then(Path::file_name)
        .ok_or(Error::Invalid("path"))?;
    remove_folder(&files.join(OPEN).join(folder))
}

/// Removes the copies that were left open when the app stopped.
pub fn close_all_copies(files: &Path) -> Result<()> {
    remove_folder(&files.join(OPEN))
}

/// Removes a folder with what is in it, if there is one.
pub(crate) fn remove_folder(folder: &Path) -> Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// A file as it is kept, and the key it can be read with.
pub(crate) struct Sealed {
    pub key: [u8; 64],
    bytes: Vec<u8>,
}

/// Encrypts a file with a new key.
pub(crate) fn seal(mut bytes: Vec<u8>) -> Sealed {
    let mut key = [0; 64];
    rand::RngCore::fill_bytes(&mut rand::rng(), &mut key);
    encrypt_in_place(rand::random(), key, &mut bytes);
    Sealed { key, bytes }
}

/// Keeps a file in the files folder, and returns the name it has there.
pub(crate) fn keep(files: &Path, sealed: &Sealed) -> Result<String> {
    std::fs::create_dir_all(files)?;
    let name = fresh_name();
    write_private(&files.join(&name), &sealed.bytes)?;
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
/// expired, were deleted or whose chat was deleted, with their decrypted
/// copies. Returns how many went, not counting the copies.
pub fn sweep(db: &Db, files: &Path) -> Result<usize> {
    let Ok(entries) = std::fs::read_dir(files) else {
        return Ok(0);
    };
    // Whoever adds a file holds the same lock until it is listed.
    let transaction = db.transaction()?;
    let (kept, ids): (HashSet<String>, HashSet<String>) = db.run(|c| {
        c.prepare("SELECT path, id FROM attachments WHERE path IS NOT NULL")?
            .query_map([], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)?.to_string()))
            })?
            .collect::<rusqlite::Result<_>>()
    })?;
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name != OPEN && !kept.contains(&name) && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    for copy in std::fs::read_dir(files.join(OPEN))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = copy.file_name().to_string_lossy().into_owned();
        if !name.split_once('-').is_some_and(|(id, _)| ids.contains(id)) {
            remove_folder(&copy.path())?;
        }
    }
    transaction.commit()?;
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

/// A file waiting to be sent: how to describe it.
pub(crate) struct Outgoing {
    pub id: i64,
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
            "SELECT id, content_type, file_name, flags, width, height FROM attachments
             WHERE message_id = ?1 AND pointer IS NULL AND path IS NOT NULL ORDER BY position",
        )?
        .query_map([message_id], |row| {
            Ok(Outgoing {
                id: row.get(0)?,
                content_type: row.get(1)?,
                file_name: row.get(2)?,
                flags: row.get(3)?,
                width: row.get(4)?,
                height: row.get(5)?,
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
    (name, key): (&str, &[u8; 64]),
    file: &crate::send::OutgoingFile,
    size: usize,
) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO attachments
             (message_id, position, content_type, file_name, size, flags, width, height, path, key,
              state, made_here)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1, 1)",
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
                key,
            ],
        )
    })?;
    Ok(())
}

/// Whether fetching the same file again would be of no use: it is no longer at
/// Signal, or it cannot be read.
pub(crate) fn is_final(error: &Error) -> bool {
    let gone = matches!(error, Error::Service(error)
        if matches!(**error, ServiceError::NotFoundError));
    gone || error.problem() != Some(crate::Problem::Unreachable)
}

/// Whether a message with files was sent from this phone, and not from another
/// device of the user's.
pub(crate) fn sent_from_here(db: &Db, message_id: i64) -> Result<bool> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT EXISTS (SELECT 1 FROM attachments WHERE message_id = ?1 AND made_here)",
            [message_id],
            |row| row.get(0),
        )
    })?)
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
