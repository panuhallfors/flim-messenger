// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the apps call. Every call blocks, so apps make it off the main thread.

use std::{path::PathBuf, sync::Arc, time::Duration};

use tokio::time::Instant;

use crate::{
    Problem, Result,
    account::{self, Account},
    client::Client,
    db::{Db, DbKey},
    link,
    lock::FetchLock,
    messages::{self, ChatId, StoredMessage},
    receive::{self, FetchReport, Limits},
    send,
    updates::{self, UpdateStatus},
};

const DATABASE: &str = "flim.sqlite";

#[uniffi::export(callback_interface)]
pub trait LinkObserver: Send + Sync {
    /// The text to show as a QR code.
    fn code(&self, url: String);

    /// Asked when the account that answered is not the one the chats on the
    /// phone belong to: whether to erase them and link to the new one
    /// (decision 009). Linking stops if the answer is no.
    fn replace_account(&self) -> bool;
}

/// Where this device stands with Signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum LinkState {
    NotLinked,
    Linked,
    /// Signal removed this device (decision 009). The chats can be read, and
    /// the user can link again or delete everything.
    Unlinked,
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
    /// Tests point the core at a fake Signal server: its address and certificate.
    #[cfg(test)]
    pub(crate) test_server: std::sync::Mutex<Option<(url::Url, String)>>,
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

    /// A client for Signal, which is the fake server in tests that name one.
    fn client(&self, db: Arc<Db>) -> Result<Client> {
        #[cfg(test)]
        if let Some((url, authority)) = self.test_server.lock().unwrap().clone() {
            return Client::open_for_test(db, url, authority);
        }
        Client::open(db)
    }

    /// Remembers that Signal removed this device, if `result` says so, and
    /// passes `result` on.
    fn noticing<T>(&self, db: &Db, result: Result<T>) -> Result<T> {
        if let Err(error) = &result
            && error.problem() == Some(Problem::Unlinked)
        {
            account::mark_unlinked(db)?;
        }
        result
    }
}

#[uniffi::export]
impl Core {
    #[uniffi::constructor]
    pub fn new(directory: String, key: Vec<u8>) -> Result<Arc<Self>> {
        Ok(Arc::new(Self {
            directory: directory.into(),
            key: DbKey::from_bytes(&key)?,
            #[cfg(test)]
            test_server: Default::default(),
        }))
    }

    pub fn link_state(&self) -> Result<LinkState> {
        let db = self.open()?;
        Ok(match (Account::load(&db)?, account::is_unlinked(&db)?) {
            (None, _) => LinkState::NotLinked,
            (Some(_), false) => LinkState::Linked,
            (Some(_), true) => LinkState::Unlinked,
        })
    }

    pub fn is_linked(&self) -> Result<bool> {
        Ok(self.link_state()? == LinkState::Linked)
    }

    /// Links with Signal on another phone.
    pub fn link(&self, device_name: String, observer: Box<dyn LinkObserver>) -> Result<()> {
        let db = self.open()?;
        block_on(async {
            link::link_direct(
                db.clone(),
                &device_name,
                |url| observer.code(url),
                || observer.replace_account(),
            )
            .await?;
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
            key.finish(db.clone(), &reply, &device_name, || {
                observer.replace_account()
            })
            .await?;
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
        // Expired messages go before anything is shown (decision 009).
        messages::expire(&db, messages::now())?;
        let result = block_on(async {
            let mut client = self.client(db.clone())?;
            if !notification_mode {
                client.refresh_registration().await?;
            }
            receive::fetch(&mut client, Limits { deadline, linger }, |_| {}).await
        });
        self.noticing(&db, result)
    }

    /// The newest messages. Those whose time has come are removed first, so
    /// that nothing expired is ever shown, also if Flim was not running
    /// (decision 009).
    pub fn recent_messages(&self, limit: u32) -> Result<Vec<StoredMessage>> {
        let db = self.open()?;
        messages::expire(&db, messages::now())?;
        messages::recent(&db, limit)
    }

    /// When the next message is due to disappear, in milliseconds since 1970,
    /// for the app to schedule its next look.
    pub fn next_expiry(&self) -> Result<Option<u64>> {
        messages::next_expiry(&*self.open()?)
    }

    /// The user has read the chat up to the message sent at `up_to`: the
    /// timers of those messages start (decision 009).
    pub fn messages_read(&self, chat_id: String, up_to: u64) -> Result<()> {
        let chat = ChatId::parse(&chat_id)?;
        messages::start_timers_through(&*self.open()?, &chat, up_to, messages::now())?;
        Ok(())
    }

    pub fn send_text(&self, chat_id: String, text: String) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result =
            block_on(async { send::send_text(&mut self.client(db.clone())?, &chat, &text).await });
        self.noticing(&db, result)
    }

    /// Reads the version file at `url` (`https://flim.me/versions.json`) if it
    /// was last read more than a day ago, and returns what it says about
    /// `installed`. `platform` is `ios` or `android`; `now` is in seconds.
    pub fn check_for_update(
        &self,
        url: String,
        platform: String,
        installed: String,
        now: i64,
    ) -> Result<UpdateStatus> {
        let db = self.open()?;
        block_on(async { updates::check(&db, &url, &platform, &installed, now).await })
    }

    /// The status the last check found, without any network.
    pub fn update_status(&self) -> Result<UpdateStatus> {
        updates::stored_status(&*self.open()?)
    }

    /// Removes this device from the Signal account and erases everything.
    /// If Signal already removed it, only the erasing is left (decision 009).
    pub fn unlink(&self) -> Result<()> {
        let db = self.open()?;
        if account::is_unlinked(&db)? {
            return db.erase();
        }
        block_on(async { Client::open(db)?.unlink().await })
    }

    /// Erases everything on the phone, for a device Signal has removed.
    pub fn delete_everything(&self) -> Result<()> {
        self.open()?.erase()
    }
}
