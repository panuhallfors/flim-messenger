// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the apps call. Every call blocks, so apps make it off the main thread.

use std::{path::PathBuf, sync::Arc, time::Duration};

use tokio::time::Instant;

use crate::{
    Result,
    account::Account,
    client::Client,
    db::{Db, DbKey},
    link,
    lock::FetchLock,
    messages::{self, ChatId, StoredMessage},
    receive::{self, FetchReport, Limits},
    send,
};

const DATABASE: &str = "flim.sqlite";

#[uniffi::export(callback_interface)]
pub trait LinkObserver: Send + Sync {
    /// The text to show as a QR code.
    fn code(&self, url: String);
}

/// The length of the database key an app makes and keeps.
#[uniffi::export]
pub fn database_key_length() -> u32 {
    crate::db::KEY_LENGTH as u32
}

/// Flim's data in one directory.
#[derive(uniffi::Object)]
pub struct Core {
    directory: PathBuf,
    key: DbKey,
}

fn block_on<T>(future: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(future)
}

impl Core {
    fn open(&self) -> Result<Arc<Db>> {
        Db::open(&self.directory.join(DATABASE), &self.key)
    }
}

#[uniffi::export]
impl Core {
    #[uniffi::constructor]
    pub fn new(directory: String, key: Vec<u8>) -> Result<Arc<Self>> {
        Ok(Arc::new(Self {
            directory: directory.into(),
            key: DbKey::from_bytes(&key)?,
        }))
    }

    pub fn is_linked(&self) -> Result<bool> {
        Ok(Account::load(&*self.open()?)?.is_some())
    }

    /// Links with Signal on another phone.
    pub fn link(&self, device_name: String, observer: Box<dyn LinkObserver>) -> Result<()> {
        let db = self.open()?;
        block_on(async {
            link::link_direct(db.clone(), &device_name, |url| observer.code(url)).await?;
            Client::open(db)?.refresh_registration().await
        })
    }

    /// Links with Signal on this phone: a link helper holds the connection
    /// while the user is in Signal, and the code is shown on another screen
    /// (decision 008). `helper` is the helper's address, such as
    /// `http://192.168.1.5:8787`.
    pub fn link_through_helper(
        &self,
        helper: String,
        device_name: String,
        observer: Box<dyn LinkObserver>,
    ) -> Result<()> {
        let db = self.open()?;
        block_on(async {
            let key = link::LinkingKey::generate();
            let reply = link::helper_reply(&helper, &key, |url| observer.code(url)).await?;
            key.finish(db.clone(), &reply, &device_name).await?;
            Client::open(db)?.refresh_registration().await
        })
    }

    /// Fetches from Signal. `notification_mode` does only what the iOS
    /// notification extension may: no upkeep of the registration.
    pub fn fetch(
        &self,
        notification_mode: bool,
        timeout_seconds: u32,
        linger_seconds: u32,
    ) -> Result<FetchReport> {
        let deadline = Instant::now() + Duration::from_secs(timeout_seconds.into());
        let linger = Duration::from_secs(linger_seconds.into());
        let _lock = FetchLock::acquire(&self.directory)?;
        let db = self.open()?;
        block_on(async {
            let mut client = Client::open(db)?;
            if !notification_mode {
                client.refresh_registration().await?;
            }
            receive::fetch(&mut client, Limits { deadline, linger }, |_| {}).await
        })
    }

    pub fn recent_messages(&self, limit: u32) -> Result<Vec<StoredMessage>> {
        messages::recent(&*self.open()?, limit)
    }

    pub fn send_text(&self, chat_id: String, text: String) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        block_on(async { send::send_text(&mut Client::open(db)?, &chat, &text).await })
    }

    pub fn unlink(&self) -> Result<()> {
        let db = self.open()?;
        block_on(async { Client::open(db)?.unlink().await })
    }
}
