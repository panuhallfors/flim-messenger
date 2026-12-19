// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the apps call. Every call blocks, so apps make it off the main thread.

use std::{path::PathBuf, sync::Arc, time::Duration};

use tokio::time::Instant;

use crate::{
    Problem, Result,
    account::{self, Account},
    attachments::{self, Attachment, SharedKind},
    automatic, blocking,
    briefs::{
        self, BriefFailure, BriefMethod, BriefResult, BriefView, CodeStatus, OnDeviceJob, Question,
    },
    calls::{self, Ringing},
    chats::{self, ChatFilter, ChatSummary, SearchResults},
    client::Client,
    contacts::{self, Contact, Title},
    conversation::{self, Receipt},
    db::{Db, DbKey},
    doorbell::{self, PushService},
    group_state::{self, GroupState, Permissions},
    link,
    link_preview::{self, Preview},
    lock::FetchLock,
    messages::{self, ChatId, Reaction, StoredMessage},
    notify::{self, Notice},
    receive::{self, FetchReport, Limits},
    safety::{self, SafetyNumber},
    send,
    settings::{self, InForce, Settings},
    timeline::{self, Timeline},
    typing,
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

/// Starts keeping the log file in `directory` (decision 019). Call it once,
/// when the app starts.
#[uniffi::export]
pub fn start_logging(directory: String) -> Result<()> {
    crate::log::start(std::path::Path::new(&directory))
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

    /// The folder the files are kept in.
    fn files(&self) -> PathBuf {
        attachments::folder(&self.directory)
    }

    /// Removes what has expired, and the files nothing holds any more
    /// (decision 009), and ends what a view-once message left open.
    fn expire(&self, db: &Db) -> Result<()> {
        if messages::expire(db, messages::now())? > 0 {
            attachments::sweep(db, &self.files())?;
        }
        attachments::finish_interrupted(db, &self.files())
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
    let _ = contacts::request_configuration(&mut client).await;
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
    /// `https://link.flim.me`, and `pairing_code` the text of the code that
    /// the page shows.
    pub fn link_through_helper(
        &self,
        helper: String,
        pairing_code: String,
        device_name: String,
        observer: Box<dyn LinkObserver>,
    ) -> Result<()> {
        let db = self.open()?;
        block_on(async {
            let key = link::LinkingKey::generate();
            let pairing = link::PairingCode::parse(&pairing_code)?;
            let reply = link::helper_reply(&helper, &pairing, &key).await?;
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
        self.expire(&db)?;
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
                let _ = doorbell::sync(&mut client).await;
                let _ = automatic::send_due(&mut client, messages::now()).await;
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
        self.expire(&db)?;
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
        self.expire(&db)?;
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
        self.expire(&db)?;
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
        self.expire(&db)?;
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
        // Only if the user has link previews on, here or in their account.
        if !settings::in_force(&*self.open()?)?.link_previews {
            return Ok(None);
        }
        match link_preview::first_link(&text) {
            Some(link) => block_on(async { link_preview::fetch(&link).await }),
            None => Ok(None),
        }
    }

    /// Writes a message with photos, videos, files or a voice message
    /// (decisions 016 and 017). The core keeps its own copy of each file, so
    /// the app may remove its own. Pictures lose where they were taken.
    pub fn write_media(
        &self,
        chat_id: String,
        files: Vec<send::OutgoingFile>,
        caption: String,
        reply_to: Option<i64>,
        view_once: bool,
    ) -> Result<StoredMessage> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let folder = self.files();
        let stored = send::write_media(
            &self.client(db.clone())?,
            &chat,
            &caption,
            reply_to,
            send::Media {
                files: &files,
                folder: &folder,
                view_once,
            },
        )?;
        chats::set_draft(&db, &chat, "")?;
        Ok(stored)
    }

    /// Fetches one file onto the phone, if it is not there.
    pub fn fetch_attachment(&self, attachment_id: i64) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            attachments::fetch(&mut self.client(db.clone())?, &self.files(), attachment_id).await
        });
        self.noticing(&db, result)
    }

    /// Fetches what is fetched without the user asking: on Wi-Fi everything
    /// that fits, on a mobile network photos only (decision 016).
    pub fn fetch_attachments_automatically(&self, on_wifi: bool) -> Result<u32> {
        let db = self.open()?;
        let result = block_on(async {
            attachments::fetch_automatically(&mut self.client(db.clone())?, &self.files(), on_wifi)
                .await
        });
        self.noticing(&db, result).map(|count| count as u32)
    }

    /// Where a file is on the phone, once it is there.
    pub fn attachment_path(&self, attachment_id: i64) -> Result<Option<String>> {
        Ok(
            attachments::path_of(&*self.open()?, &self.files(), attachment_id)?
                .map(|path| path.to_string_lossy().into_owned()),
        )
    }

    /// A voice message was listened to: the user's other devices are told.
    pub fn voice_message_played(&self, attachment_id: i64) -> Result<()> {
        let db = self.open()?;
        if let Some((sender, sent_at)) = attachments::mark_played(&db, attachment_id)? {
            let result = block_on(async {
                send::send_viewed(&mut self.client(db.clone())?, &sender, sent_at).await
            });
            return match self.noticing(&db, result) {
                Err(error) if error.problem() == Some(Problem::Unreachable) => Ok(()),
                other => other,
            };
        }
        Ok(())
    }

    /// The user opens a message that can be seen once. The files can be shown
    /// now; [`Core::finish_view_once`] removes them.
    pub fn open_view_once(&self, message_id: i64) -> Result<Vec<Attachment>> {
        let db = self.open()?;
        attachments::open_view_once(&db, message_id)?;
        Ok(messages::get(&db, message_id)?
            .map(|message| message.attachments)
            .unwrap_or_default())
    }

    /// The user is done looking: it is gone here and on the other devices.
    pub fn finish_view_once(&self, message_id: i64) -> Result<()> {
        let db = self.open()?;
        if let Some((sender, sent_at)) =
            attachments::finish_view_once(&db, &self.files(), message_id)?
        {
            let result = block_on(async {
                send::send_view_once_open(&mut self.client(db.clone())?, &sender, sent_at).await
            });
            return match self.noticing(&db, result) {
                Err(error) if error.problem() == Some(Problem::Unreachable) => Ok(()),
                other => other,
            };
        }
        Ok(())
    }

    /// Everything shared in a chat: media, files or links.
    pub fn shared(
        &self,
        chat_id: String,
        kind: SharedKind,
        limit: u32,
    ) -> Result<Vec<StoredMessage>> {
        let db = self.open()?;
        self.expire(&db)?;
        attachments::shared(&db, &ChatId::parse(&chat_id)?, kind, limit)
    }

    /// Sends the messages that are waiting, oldest first.
    pub fn send_waiting(&self) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            let mut client = self.client(db.clone())?;
            send::send_pending(&mut client, &self.files()).await?;
            // Answers to people who have just shown that they use Flim (decision 021).
            automatic::send_due(&mut client, messages::now()).await
        });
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

    /// The log of the last days, for the user to save and share. It holds no
    /// messages, names, numbers or keys.
    pub fn log_text(&self) -> Result<String> {
        crate::log::read(&self.directory)
    }

    /// What the user has set in Flim (decision 019).
    pub fn settings(&self) -> Result<Settings> {
        settings::get(&*self.open()?)
    }

    pub fn set_settings(&self, settings: Settings) -> Result<()> {
        settings::set(&*self.open()?, &settings)
    }

    /// What is in force: the choice here, or else the account's.
    pub fn settings_in_force(&self) -> Result<InForce> {
        settings::in_force(&*self.open()?)
    }

    /// Says where the relay is. Call it at each start.
    pub fn doorbell_configure(&self, relay_url: String) -> Result<()> {
        doorbell::configure(&*self.open()?, &relay_url)
    }

    /// Gives the relay the push address of this phone, or the new one when it
    /// changes. Only then does Flim give tokens to the people it writes to.
    pub fn doorbell_register(&self, push_address: String, service: PushService) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            doorbell::register(&mut self.client(db.clone())?, &push_address, service).await
        });
        self.noticing(&db, result)
    }

    /// Mutes a chat for the doorbell: until a time in milliseconds, for good
    /// (`u64::MAX`), or not at all.
    pub fn doorbell_muted(&self, chat_id: String, until: Option<u64>) -> Result<()> {
        doorbell::set_muted(&*self.open()?, &ChatId::parse(&chat_id)?, until)
    }

    /// Brings the relay in line with the tokens here. Call it after a fetch.
    pub fn doorbell_sync(&self) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async { doorbell::sync(&mut self.client(db.clone())?).await });
        self.noticing(&db, result)
    }

    /// What a voice message shows: title, summary, transcript or the reason
    /// it failed (decision 023).
    pub fn brief_view(&self, message_id: i64) -> Result<BriefView> {
        briefs::view(&*self.open()?, message_id)
    }

    /// Tells the core that a transcription method is in use, so that the user's
    /// voice messages carry the mark and received ones are made.
    pub fn brief_method_in_use(&self, in_use: bool) -> Result<()> {
        briefs::set_method_in_use(&*self.open()?, in_use)
    }

    /// The received voice messages that should get a brief now, newest first.
    /// Call it when Flim opens, and do them one at a time.
    pub fn brief_candidates(&self) -> Result<Vec<i64>> {
        let db = self.open()?;
        briefs::candidates(&db, messages::now(), briefs::method_in_use(&db)?)
    }

    /// Makes a brief with a method that runs on a server, and shares it if it
    /// is the user's own voice message and the minute has not passed. Returns
    /// why it failed, if it did.
    pub fn make_brief(&self, message_id: i64, method: BriefMethod) -> Result<Option<BriefFailure>> {
        let db = self.open()?;
        block_on(async {
            briefs::make(
                &mut self.client(db.clone())?,
                &self.files(),
                message_id,
                &method,
                messages::now(),
            )
            .await
        })
    }

    /// For a method on the phone itself: the audio and the chat context.
    pub fn brief_start_on_device(&self, message_id: i64) -> Result<OnDeviceJob> {
        let db = self.open()?;
        let (audio_path, context) = block_on(async {
            briefs::start_on_device(
                &mut self.client(db.clone())?,
                &self.files(),
                message_id,
                messages::now(),
            )
            .await
        })?;
        Ok(OnDeviceJob {
            audio_path,
            context: context.into_iter().map(Into::into).collect(),
        })
    }

    /// The result of a method on the phone itself, or why it failed. A result
    /// on the user's own voice message is shared by itself if it is in time.
    pub fn brief_finish_on_device(
        &self,
        message_id: i64,
        result: Option<BriefResult>,
        failure: Option<BriefFailure>,
    ) -> Result<()> {
        let db = self.open()?;
        briefs::finish_on_device(
            &db,
            message_id,
            result
                .map(Into::into)
                .ok_or(failure.unwrap_or(BriefFailure::General)),
        )?;
        if result_is_ready(&db, message_id)? {
            let _ = block_on(async {
                briefs::share(&mut self.client(db.clone())?, message_id, messages::now()).await
            });
        }
        Ok(())
    }

    /// The question about visible summaries, if it should be asked now.
    pub fn brief_question(&self, message_id: i64) -> Result<Option<Question>> {
        briefs::question(&*self.open()?, message_id, messages::now())
    }

    /// The answer to the question: send summaries (and send this one), or not.
    pub fn brief_answer(&self, message_id: i64, send: bool) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            briefs::answer(
                &mut self.client(db.clone())?,
                message_id,
                send,
                messages::now(),
            )
            .await
        });
        self.noticing(&db, result)
    }

    /// "Share summary" in the message menu.
    pub fn brief_share(&self, message_id: i64) -> Result<()> {
        let db = self.open()?;
        let result = block_on(async {
            briefs::share_visible(&mut self.client(db.clone())?, message_id, messages::now()).await
        });
        self.noticing(&db, result)
    }

    /// The check at the end of the setup (decision 024): the method makes a
    /// brief of the sample recording. Returns why it failed, if it did.
    pub fn brief_check_method(
        &self,
        sample_path: String,
        content_type: String,
        method: BriefMethod,
    ) -> Result<Option<BriefFailure>> {
        block_on(briefs::check_method(&sample_path, &content_type, &method))
    }

    /// Asks Flim's service whether an invitation code is in use.
    pub fn brief_check_code(&self, address: String, code: String) -> Result<CodeStatus> {
        block_on(briefs::check_code(&address, &code))
    }

    /// The notifications to show now, each given once (decision 020).
    /// `open_chat` is the chat on the screen, whose messages do not notify.
    pub fn notices_due(&self, open_chat: Option<String>) -> Result<Vec<Notice>> {
        let db = self.open()?;
        self.expire(&db)?;
        let now = messages::now();
        notify::tidy(&db, now)?;
        notify::due(&db, now, open_chat.as_deref())
    }

    /// Keys of notifications shown earlier that should be removed: read on any
    /// device, deleted, or expired.
    pub fn notices_withdrawn(&self) -> Result<Vec<String>> {
        let db = self.open()?;
        self.expire(&db)?;
        notify::withdrawn(&db)
    }

    /// The calls that ring now, for the quiet banner (decision 018). Flim
    /// cannot answer them.
    pub fn ringing_calls(&self) -> Result<Vec<Ringing>> {
        calls::ringing(&*self.open()?, messages::now())
    }

    /// Who is typing in a chat now.
    pub fn typing(&self, chat_id: String) -> Result<Vec<String>> {
        typing::typing_in(&*self.open()?, &ChatId::parse(&chat_id)?, messages::now())
    }

    /// The user started or stopped typing in a chat. Nothing is sent if they
    /// send no typing indicators.
    pub fn send_typing(&self, chat_id: String, started: bool) -> Result<()> {
        let db = self.open()?;
        let chat = ChatId::parse(&chat_id)?;
        let result = block_on(async {
            send::send_typing(&mut self.client(db.clone())?, &chat, started).await
        });
        self.noticing(&db, result)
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

fn result_is_ready(db: &Db, message_id: i64) -> Result<bool> {
    Ok(briefs::view(db, message_id)?.state == briefs::BriefState::Ready)
}
