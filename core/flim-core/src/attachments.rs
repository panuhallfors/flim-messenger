// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Files that go through Signal's file servers: fetched and decrypted here.

use futures::io::AsyncReadExt;
use libsignal_service::{attachment_cipher::decrypt_in_place, proto::AttachmentPointer};

use crate::{Error, Result, client::Client};

/// The most that is read into memory in one go: what Signal allows for a
/// message's file is more, and is read in pieces (decision 016).
pub const MAX_IN_MEMORY: u64 = 64 * 1024 * 1024;

/// Fetches and decrypts a file. Whatever the file server sends that does not
/// match its digest or MAC is an error.
pub async fn download(client: &mut Client, pointer: &AttachmentPointer) -> Result<Vec<u8>> {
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
