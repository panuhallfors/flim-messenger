// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the apps call. Every call blocks, so apps make it off the main thread.

use std::{path::PathBuf, sync::Arc, time::Duration};

use tokio::time::Instant;

use crate::{
    Problem, Result,
    account::{self, Account},
    blocking,
    chats::{self, ChatFilter, ChatSummary, SearchResults},
    client::Client,
    contacts::{self, Contact, Title},
    conversation::{self, Receipt},
    db::{Db, DbKey},
    group_state::{self, GroupState, Permissions},
    link,
    link_preview::{self, Preview},
    lock::FetchLock,
    messages::{self, ChatId, Reaction, StoredMessage},
    receive::{self, FetchReport, Limits},
    safety::{self, SafetyNumber},
    send,
    timeline::{self, Timeline},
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

/// One entry of the block list.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct Blocked {
    pub kind: String,
    pub value: String,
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
        let db = Db::open(&self.directory.join(DATABASE), &self.key)?;
        conversation::reread_after_update(&db)?;
        Ok(db)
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

/// What follows a link: the registration is kept up, and the main device is
/// asked for the contacts and the block list, which arrive with the next fetch.
async fn after_linking(db: Arc<Db>) -> Result<()> {
    let mut client = Client::open(db)?;
    client.refresh_registration().await?;
    let _ = contacts::request(&mut client).await;
    let _ = blocking::request_list(&mut client).await;
    Ok(())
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
            after_linking(db).await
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
            after_linking(db).await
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
            let report = receive::fetch(&mut client, Limits { deadline, linger }, |_| {}).await?;
            // Groups that messages say have changed are read again, unless this
            // is the notification extension, which only has memory for the messages.
            if !notification_mode {
                let _ = contacts::import_waiting(&mut client).await;
                let _ = crate::groups::refresh_stale(&mut client).await;
            }
            Ok(report)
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

    /// The user has read the chat up to the message sent at `up_to`: they are
    /// read here, the timers of those messages start (decision 009), and the
    /// user's other devices are told. If they cannot be told for lack of a
    /// connection, this device still has it right.
    pub fn messages_read(&self, chat_id: String, up_to: u64) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result =
            block_on(async { send::mark_read(&mut self.client(db.clone())?, &chat, up_to).await });
        match self.noticing(&db, result) {
            Err(error) if error.problem() == Some(Problem::Unreachable) => Ok(()),
            other => other,
        }
    }

    /// The chats to show, in order (decision 010).
    pub fn chats(&self, filter: ChatFilter) -> Result<Vec<ChatSummary>> {
        let db = self.open()?;
        messages::expire(&db, messages::now())?;
        let own = Account::require(&db)?.aci().into();
        chats::list(&db, &own, filter, messages::now())
    }

    /// Whether the Requests filter is shown.
    pub fn has_requests(&self) -> Result<bool> {
        chats::has_requests(&*self.open()?)
    }

    /// People, groups and what was said, also in archived chats. Nothing
    /// leaves the phone.
    pub fn search(&self, text: String, limit: u32) -> Result<SearchResults> {
        let db = self.open()?;
        messages::expire(&db, messages::now())?;
        chats::search(&db, &text, limit)
    }

    /// The user's contacts, from A to Z.
    pub fn contacts(&self) -> Result<Vec<Contact>> {
        contacts::list(&*self.open()?)
    }

    /// What a chat is called.
    pub fn title(&self, chat_id: String) -> Result<Title> {
        contacts::title(&*self.open()?, &ChatId::parse(&chat_id)?)
    }

    /// Asks the main device for the contacts; they arrive with a later fetch.
    pub fn request_contacts(&self) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async { contacts::request(&mut self.client(db.clone())?).await });
        self.noticing(&db, result)
    }

    /// What is known of a group: its name, members and rules.
    pub fn group(&self, chat_id: String) -> Result<Option<GroupState>> {
        group_state::load(&*self.open()?, &ChatId::parse(&chat_id)?)
    }

    /// What the user may do in a group; the app offers nothing else.
    pub fn group_permissions(&self, chat_id: String) -> Result<Option<Permissions>> {
        let db = self.open()?;
        let own = Account::require(&db)?.aci().service_id_string();
        Ok(group_state::load(&db, &ChatId::parse(&chat_id)?)?
            .map(|group| group_state::permissions(&group, &own)))
    }

    /// What a chat shows (decision 012).
    pub fn timeline(
        &self,
        chat_id: String,
        limit: u32,
        utc_offset_seconds: i32,
    ) -> Result<Timeline> {
        let db = self.open()?;
        messages::expire(&db, messages::now())?;
        timeline::build(&db, &ChatId::parse(&chat_id)?, limit, utc_offset_seconds)
    }

    pub fn set_draft(&self, chat_id: String, text: String) -> Result<()> {
        chats::set_draft(&*self.open()?, &ChatId::parse(&chat_id)?, &text)
    }

    pub fn draft(&self, chat_id: String) -> Result<Option<String>> {
        chats::draft(&*self.open()?, &ChatId::parse(&chat_id)?)
    }

    pub fn reactions(&self, message_id: i64) -> Result<Vec<Reaction>> {
        let db = self.open()?;
        match messages::get(&db, message_id)? {
            Some(message) => messages::reactions(&db, &message),
            None => Ok(Vec::new()),
        }
    }

    /// The texts a message had before it was edited, oldest first.
    pub fn earlier_versions(&self, message_id: i64) -> Result<Vec<String>> {
        conversation::earlier_versions(&*self.open()?, message_id)
    }

    /// Who has had or read one of the user's messages, and when.
    pub fn receipts(&self, message_id: i64) -> Result<Vec<Receipt>> {
        conversation::receipts_of(&*self.open()?, message_id)
    }

    /// Writes a message, replying to `reply_to` if given, and sends what is
    /// waiting. The message is kept even if there is no connection: it is sent
    /// by [`Core::send_waiting`] when the connection returns.
    pub fn write_text(
        &self,
        chat_id: String,
        text: String,
        reply_to: Option<i64>,
        preview: Option<Preview>,
    ) -> Result<StoredMessage> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let stored = send::write_text(&self.client(db.clone())?, &chat, &text, reply_to, preview)?;
        // The draft has become a message.
        chats::set_draft(&db, &chat, "")?;
        Ok(stored)
    }

    /// The preview of the first link in a text, fetched from the page by this
    /// phone. None if there is no link or the page gives nothing to show
    /// (decision 012). Not for a message request that is not accepted.
    pub fn preview_of_link(&self, text: String) -> Result<Option<Preview>> {
        match link_preview::first_link(&text) {
            Some(link) => block_on(async { link_preview::fetch(&link).await }),
            None => Ok(None),
        }
    }

    /// Sends the messages that are waiting, oldest first.
    pub fn send_waiting(&self) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async { send::send_pending(&mut self.client(db.clone())?).await });
        self.noticing(&db, result)
    }

    /// Makes a message that was not sent wait to be sent again.
    pub fn retry(&self, message_id: i64) -> Result<()> {
        let db = self.open()?;
        send::retry(&self.client(db)?, message_id)
    }

    /// Reacts with an emoji; the same one again, or `None`, takes it back.
    pub fn react(&self, message_id: i64, emoji: Option<String>) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            send::send_reaction(&mut self.client(db.clone())?, message_id, emoji.as_deref()).await
        });
        self.noticing(&db, result)
    }

    /// The safety number to compare with a person, if there has been a
    /// conversation to make one from.
    pub fn safety_number(&self, chat_id: String) -> Result<Option<SafetyNumber>> {
        let db = self.open()?;
        let own = Account::require(&db)?.aci().into();
        safety::number(&db, &own, &ChatId::parse(&chat_id)?)
    }

    /// Compares with a code scanned from the person's phone; a match marks
    /// them as verified. Whether it matched is told as it is.
    pub fn compare_safety_number(&self, chat_id: String, scanned: Vec<u8>) -> Result<bool> {
        let db = self.open()?;
        let own = Account::require(&db)?.aci().into();
        safety::compare(&db, &own, &ChatId::parse(&chat_id)?, &scanned)
    }

    pub fn set_verified(&self, chat_id: String, verified: bool) -> Result<()> {
        safety::set_verified(&*self.open()?, &ChatId::parse(&chat_id)?, verified)
    }

    pub fn is_verified(&self, chat_id: String) -> Result<bool> {
        safety::is_verified(&*self.open()?, &ChatId::parse(&chat_id)?)
    }

    /// Whether the next message to a verified person whose number changed
    /// must be confirmed first.
    pub fn needs_confirmation(&self, chat_id: String) -> Result<bool> {
        safety::needs_confirmation(&*self.open()?, &ChatId::parse(&chat_id)?)
    }

    /// The user accepts the new number: waiting messages can be sent.
    pub fn confirm_safety_number_change(&self, chat_id: String) -> Result<()> {
        safety::confirm_change(&*self.open()?, &ChatId::parse(&chat_id)?)
    }

    /// Accepts a message request, on all the user's devices.
    pub fn accept_request(&self, chat_id: String) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result =
            block_on(async { blocking::accept(&mut self.client(db.clone())?, &chat).await });
        self.noticing(&db, result)
    }

    /// Deletes a message request and its chat, on all the user's devices.
    pub fn delete_request(&self, chat_id: String) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result = block_on(async {
            blocking::delete_request(&mut self.client(db.clone())?, &chat).await
        });
        self.noticing(&db, result)
    }

    /// Blocks a person or group as the answer to a message request.
    pub fn block(&self, chat_id: String) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result =
            block_on(async { blocking::block(&mut self.client(db.clone())?, &chat).await });
        self.noticing(&db, result)
    }

    /// Unblocks, changing the list on all the user's devices.
    pub fn unblock(&self, chat_id: String) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result = block_on(async {
            blocking::set_in_list(&mut self.client(db.clone())?, &chat, false).await
        });
        self.noticing(&db, result)
    }

    /// Everyone the user has blocked, as kind (`aci`, `group` or `number`) and
    /// value, also those blocked in Signal.
    pub fn blocked(&self) -> Result<Vec<Blocked>> {
        Ok(blocking::entries(&*self.open()?)?
            .into_iter()
            .map(|(kind, value)| Blocked { kind, value })
            .collect())
    }

    /// Sets how long messages last in a chat with one person; 0 turns it off.
    pub fn set_timer(&self, chat_id: String, seconds: u32) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result = block_on(async {
            send::set_timer(&mut self.client(db.clone())?, &chat, seconds).await
        });
        self.noticing(&db, result)
    }

    pub fn edit(&self, message_id: i64, text: String) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            send::send_edit(&mut self.client(db.clone())?, message_id, &text).await
        });
        self.noticing(&db, result)
    }

    pub fn delete_for_everyone(&self, message_id: i64) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            send::send_delete_for_everyone(&mut self.client(db.clone())?, message_id).await
        });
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
