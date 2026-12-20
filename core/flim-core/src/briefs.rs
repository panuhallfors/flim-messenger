// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Title, summary and transcript of a voice message (decision 023): what is
//! kept, which results are believed, when a brief is made here, and what is
//! shared with whom and when. How speech becomes text is the method's work
//! (decisions 025 to 027); the core owns the rules, the timing and the limits.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use flim_brief::{Audio, Brief, ContextItem, Failure, SUMMARY_MAX, TITLE_MAX, cut};
use libsignal_protocol::ServiceId;
use prost::Message;
use rusqlite::{OptionalExtension, params};

use crate::{
    Error, Result,
    attachments::{self, AttachmentState},
    client::Client,
    contacts,
    db::Db,
    flim_data::{BriefData, FlimData, NoBrief},
    messages::{self, ChatId, MessageKind, StoredMessage},
    settings::{self, SummaryChoice},
};

const MINUTE: u64 = 60_000;
const MONTH: u64 = 30 * 24 * 60 * MINUTE;
/// A brief is shared by itself, and a sender's version waited for, this long
/// after the voice message was sent.
pub const WITHIN_MS: u64 = MINUTE;
/// How many messages before the voice message go with it as context.
const CONTEXT_MESSAGES: usize = 5;

// What a row says about a voice message.
const EXPECTED: i64 = 0;
const NONE_COMING: i64 = 1;
const WORKING: i64 = 2;
const READY: i64 = 3;
const FAILED: i64 = 4;

/// Why no brief was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum BriefFailure {
    General,
    TooLong,
    NoMethod,
    NoAnswer,
    ServiceFault,
    AllowanceUsedUp,
    TooManyRequests,
    SignInRefused,
    WrongSettings,
    UnusableAnswer,
}

impl From<Failure> for BriefFailure {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::General => Self::General,
            Failure::TooLong => Self::TooLong,
            Failure::NoMethod => Self::NoMethod,
            Failure::NoAnswer => Self::NoAnswer,
            Failure::ServiceFault => Self::ServiceFault,
            Failure::AllowanceUsedUp => Self::AllowanceUsedUp,
            Failure::TooManyRequests => Self::TooManyRequests,
            Failure::SignInRefused => Self::SignInRefused,
            Failure::WrongSettings => Self::WrongSettings,
            Failure::UnusableAnswer => Self::UnusableAnswer,
        }
    }
}

impl BriefFailure {
    fn code(self) -> i64 {
        self as i64
    }

    fn from_code(code: i64) -> Self {
        [
            Self::General,
            Self::TooLong,
            Self::NoMethod,
            Self::NoAnswer,
            Self::ServiceFault,
            Self::AllowanceUsedUp,
            Self::TooManyRequests,
            Self::SignInRefused,
            Self::WrongSettings,
            Self::UnusableAnswer,
        ]
        .get(usize::try_from(code).unwrap_or(0))
        .copied()
        .unwrap_or(Self::General)
    }
}

/// How a brief is made here. The keys come from the app's secure storage for
/// each attempt, and are never kept or logged by the core. A method that runs
/// on the phone itself is the app's: it asks for [`start_on_device`] and gives
/// the result to [`finish_on_device`].
#[derive(Clone, uniffi::Enum)]
pub enum BriefMethod {
    Custom {
        transcription_address: String,
        transcription_key: String,
        transcription_model: String,
        summary_address: String,
        summary_key: String,
        summary_model: String,
    },
    Flim {
        code: String,
        /// Flim's service. The app says where, so that a test can point elsewhere.
        address: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum BriefState {
    /// Nothing, and nothing is on its way.
    None,
    /// The sender's version may still come, for up to a minute.
    Expected,
    /// A method is working on it, here or at the sender.
    Working,
    Ready,
    Failed,
}

/// What the message shows (decision 023).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BriefView {
    pub state: BriefState,
    pub title: String,
    pub summary: String,
    pub transcript: String,
    /// Made on this phone, so it stays here.
    pub made_here: bool,
    pub failure: Option<BriefFailure>,
    /// "Share summary" is offered: it is the user's own voice message, there is
    /// a result, and no visible reply has been sent.
    pub can_share_visible: bool,
}

struct Row {
    state: i64,
    title: String,
    summary: String,
    transcript: String,
    made_here: bool,
    failure: Option<i64>,
    server_at: u64,
    seen_at: u64,
    shared_hidden: bool,
    shared_visible: bool,
}

fn row(db: &Db, chat: &str, sender: &str, sent_at: u64) -> Result<Option<Row>> {
    Ok(db.run(|c| {
        c.query_row(
            "SELECT state, title, summary, transcript, made_here, failure, server_at, seen_at,
                    shared_hidden, shared_visible
             FROM briefs WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3",
            params![chat, sender, sent_at as i64],
            |r| {
                Ok(Row {
                    state: r.get(0)?,
                    title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    summary: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    transcript: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    made_here: r.get(4)?,
                    failure: r.get(5)?,
                    server_at: r.get::<_, i64>(6)? as u64,
                    seen_at: r.get::<_, i64>(7)? as u64,
                    shared_hidden: r.get(8)?,
                    shared_visible: r.get(9)?,
                })
            },
        )
        .optional()
    })?)
}

fn is_voice(message: &StoredMessage) -> bool {
    message.attachments.iter().any(|file| file.voice_message)
}

/// What the message shows.
pub fn view(db: &Db, message_id: i64) -> Result<BriefView> {
    let none = BriefView {
        state: BriefState::None,
        title: String::new(),
        summary: String::new(),
        transcript: String::new(),
        made_here: false,
        failure: None,
        can_share_visible: false,
    };
    let Some(message) = messages::get(db, message_id)? else {
        return Ok(none);
    };
    let Some(row) = row(db, &message.chat_id, &message.sender, message.sent_at)? else {
        return Ok(none);
    };
    let state = match row.state {
        // Only for the minute it may take: after that nothing is on its way.
        EXPECTED if messages::now() >= row.server_at + WITHIN_MS => BriefState::None,
        EXPECTED => BriefState::Expected,
        WORKING => BriefState::Working,
        READY => BriefState::Ready,
        FAILED => BriefState::Failed,
        _ => BriefState::None,
    };
    Ok(BriefView {
        state,
        title: row.title,
        summary: row.summary,
        transcript: row.transcript,
        made_here: row.made_here,
        failure: (row.state == FAILED).then(|| BriefFailure::from_code(row.failure.unwrap_or(0))),
        can_share_visible: message.outgoing && row.state == READY && !row.shared_visible,
    })
}

// ---- what arrives ----

/// A voice message marked "brief expected" arrived (decision 021).
pub(crate) fn expect(
    db: &Db,
    chat: &ChatId,
    sender: &str,
    sent_at: u64,
    server_at: u64,
    now: u64,
) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT OR IGNORE INTO briefs (chat_id, sender, sent_at, state, server_at, seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                chat.to_text(),
                sender,
                sent_at as i64,
                EXPECTED,
                server_at as i64,
                now as i64
            ],
        )
    })?;
    Ok(())
}

/// The sender says no brief is coming for a voice message.
pub(crate) fn none_coming(db: &Db, chat: &ChatId, sender: &str, target: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO briefs (chat_id, sender, sent_at, state) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (chat_id, sender, sent_at) DO UPDATE SET state = ?4
             WHERE briefs.state = ?5",
            params![chat.to_text(), sender, target as i64, NONE_COMING, EXPECTED],
        )
    })?;
    Ok(())
}

/// The sender's brief. It is believed only because it names a voice message of
/// the same person in the same chat, which the key says. The first result to be
/// ready is kept.
pub(crate) fn from_sender(db: &Db, chat: &ChatId, sender: &str, brief: &BriefData) -> Result<()> {
    store(
        db,
        &chat.to_text(),
        sender,
        brief.target,
        &Brief {
            title: brief.title.clone(),
            summary: brief.summary.clone(),
            transcript: brief.transcript.clone(),
        },
        false,
    )
}

/// Keeps a result, unless there is one already or the voice message has been
/// deleted. The sender's may come before its voice message; one made here is
/// for a message that has to be there still.
fn store(
    db: &Db,
    chat: &str,
    sender: &str,
    sent_at: u64,
    brief: &Brief,
    made_here: bool,
) -> Result<()> {
    let brief = brief.clone().limited();
    db.run(|c| {
        c.execute(
            "INSERT INTO briefs (chat_id, sender, sent_at, state, title, summary, transcript, made_here)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8
             WHERE COALESCE((SELECT NOT deleted FROM messages
                             WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3), NOT ?8)
             ON CONFLICT (chat_id, sender, sent_at) DO UPDATE SET
               state = ?4, title = ?5, summary = ?6, transcript = ?7, made_here = ?8, failure = NULL
             WHERE briefs.state != ?4",
            params![chat, sender, sent_at as i64, READY, brief.title, brief.summary, brief.transcript, made_here],
        )
    })?;
    Ok(())
}

// ---- making one here ----

/// The text of a message as context for a method (decision 023).
fn context_text(db: &Db, message: &StoredMessage) -> Result<String> {
    if message.deleted {
        return Ok("Not available".into());
    }
    if message.view_once {
        return Ok(kind_of(message).into());
    }
    if message.kind == MessageKind::Unsupported {
        return Ok("Message".into());
    }
    if is_voice(message) {
        return Ok(
            match row(db, &message.chat_id, &message.sender, message.sent_at)? {
                Some(row) if row.state == READY => format!(
                    "Voice message. Title: {}. Summary: {}. Transcript: {}",
                    row.title, row.summary, row.transcript
                ),
                _ => "Voice message".into(),
            },
        );
    }
    if message.attachments.is_empty() {
        return Ok(message.body.clone());
    }
    let caption = message
        .attachments
        .iter()
        .find_map(|file| file.caption.clone())
        .unwrap_or_else(|| message.body.clone());
    Ok(if caption.is_empty() {
        kind_of(message).into()
    } else {
        format!("{}: {caption}", kind_of(message))
    })
}

fn kind_of(message: &StoredMessage) -> &'static str {
    match message
        .attachments
        .first()
        .map(|file| file.content_type.as_str())
    {
        Some(t) if t.starts_with("image/") => "Photo",
        Some(t) if t.starts_with("video/") => "Video",
        Some(t) if t.starts_with("audio/") => "Voice message",
        Some(_) => "File",
        None => "Message",
    }
}

fn name_of(db: &Db, own: &str, sender: &str) -> Result<String> {
    if sender == own {
        return Ok("Me".into());
    }
    let chat = ServiceId::parse_from_service_id_string(sender).map(ChatId::Contact);
    let title = match chat {
        Some(chat) => contacts::title(db, &chat)?,
        None => return Ok("Unknown".into()),
    };
    Ok(title
        .name
        .or(title.number)
        .unwrap_or_else(|| "Unknown".into()))
}

/// The reply target, if there is one, and the five messages before the voice
/// message, oldest first. Text only, each with the sender's name.
pub fn context(db: &Db, message_id: i64) -> Result<Vec<ContextItem>> {
    let Some(message) = messages::get(db, message_id)? else {
        return Ok(Vec::new());
    };
    let own = own_id(db)?;
    let mut items = Vec::new();
    if let Some(quote) = &message.quote {
        let target = messages::find(db, &message.chat_id, &quote.author, quote.sent_at)?;
        let text = match &target {
            Some(target) => context_text(db, target)?,
            None if quote.body.is_empty() => "Not available".into(),
            None => quote.body.clone(),
        };
        items.push(ContextItem {
            reply_target: true,
            sender: name_of(db, &own, &quote.author)?,
            text,
        });
    }
    let before: Vec<i64> = db.run(|c| {
        c.prepare(
            "SELECT id FROM messages WHERE chat_id = ?1 AND kind != 2 AND sent_at < ?2
             ORDER BY sent_at DESC LIMIT ?3",
        )?
        .query_map(
            params![
                message.chat_id,
                message.sent_at as i64,
                CONTEXT_MESSAGES as i64
            ],
            |r| r.get(0),
        )?
        .collect()
    })?;
    for id in before.into_iter().rev() {
        if let Some(earlier) = messages::get(db, id)? {
            items.push(ContextItem {
                reply_target: false,
                sender: name_of(db, &own, &earlier.sender)?,
                text: context_text(db, &earlier)?,
            });
        }
    }
    Ok(items)
}

fn own_id(db: &Db) -> Result<String> {
    Ok(crate::account::Account::require(db)?
        .aci()
        .service_id_string())
}

/// Marks that a method is working on a voice message here.
pub(crate) fn begin(db: &Db, message: &StoredMessage, now: u64) -> Result<()> {
    db.run(|c| {
        c.execute(
            "INSERT INTO briefs (chat_id, sender, sent_at, state, seen_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (chat_id, sender, sent_at) DO UPDATE SET state = ?4
             WHERE briefs.state != ?6",
            params![message.chat_id, message.sender, message.sent_at as i64, WORKING, now as i64, READY],
        )
    })?;
    Ok(())
}

fn fail(db: &Db, message: &StoredMessage, failure: BriefFailure) -> Result<()> {
    db.run(|c| {
        c.execute(
            "UPDATE briefs SET state = ?4, failure = ?5
             WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3 AND state != ?6",
            params![
                message.chat_id,
                message.sender,
                message.sent_at as i64,
                FAILED,
                failure.code(),
                READY
            ],
        )
    })?;
    Ok(())
}

/// For a method on the phone itself: marks that it is working, and gives what
/// it needs: the path of the audio and the chat context. The audio is fetched
/// first if it has not been.
pub async fn start_on_device(
    client: &mut Client,
    files: &Path,
    message_id: i64,
    now: u64,
) -> Result<(String, Vec<ContextItem>)> {
    let message = voice_message(&client.db, message_id)?;
    begin(&client.db, &message, now)?;
    let copy = ensure_audio(client, files, &message)
        .await
        .and_then(|(file, _)| {
            attachments::open_copy(&client.db, files, file)?.ok_or(Error::Invalid("no audio"))
        });
    match copy {
        Ok(path) => Ok((
            path.to_string_lossy().into_owned(),
            context(&client.db, message_id)?,
        )),
        Err(error) => {
            fail(&client.db, &message, no_audio(&error))?;
            Err(error)
        }
    }
}

/// Why there is no brief when the recording itself could not be had.
fn no_audio(error: &Error) -> BriefFailure {
    if attachments::is_final(error) {
        BriefFailure::General
    } else {
        BriefFailure::NoAnswer
    }
}

/// The result of a method, or why it failed. It is gone with the voice message
/// if that was deleted or expired meanwhile.
pub fn finish_on_device(
    db: &Db,
    message_id: i64,
    result: std::result::Result<Brief, BriefFailure>,
) -> Result<()> {
    let Some(message) = messages::get(db, message_id)? else {
        return Ok(());
    };
    match result {
        Ok(brief) => store(
            db,
            &message.chat_id,
            &message.sender,
            message.sent_at,
            &brief,
            true,
        ),
        Err(failure) => fail(db, &message, failure),
    }
}

fn voice_message(db: &Db, message_id: i64) -> Result<StoredMessage> {
    messages::get(db, message_id)?
        .filter(|message| is_voice(message) && !message.deleted)
        .ok_or(Error::Invalid("not a voice message"))
}

/// Fetches the recording if it is not on the phone yet. Returns which file it
/// is, and its type.
async fn ensure_audio(
    client: &mut Client,
    files: &Path,
    message: &StoredMessage,
) -> Result<(i64, String)> {
    let file = message
        .attachments
        .iter()
        .find(|file| file.voice_message)
        .ok_or(Error::Invalid("not a voice message"))?;
    if file.state != AttachmentState::Present {
        attachments::fetch(client, files, file.id).await?;
    }
    Ok((file.id, file.content_type.clone()))
}

/// Makes a brief for a voice message with a method that runs on a server, and
/// shares it if it is the user's own voice message and the minute has not
/// passed. Returns why it failed, if it did, which is also what the message
/// then shows.
pub async fn make(
    client: &mut Client,
    files: &Path,
    message_id: i64,
    method: &BriefMethod,
    now: u64,
) -> Result<Option<BriefFailure>> {
    let message = voice_message(&client.db, message_id)?;
    if row(
        &client.db,
        &message.chat_id,
        &message.sender,
        message.sent_at,
    )?
    .is_some_and(|r| r.state == READY)
    {
        return Ok(None);
    }
    let started = Instant::now();
    begin(&client.db, &message, now)?;
    let audio = ensure_audio(client, files, &message)
        .await
        .and_then(|(file, content_type)| {
            Ok(Audio {
                bytes: attachments::contents(&client.db, files, file)?
                    .ok_or(Error::Invalid("no audio"))?,
                content_type,
            })
        });
    let result = match audio {
        Ok(audio) => {
            let context = context(&client.db, message_id)?;
            run(method, &audio, context).await.map_err(Into::into)
        }
        Err(error) => Err(no_audio(&error)),
    };
    let failure = result.as_ref().err().copied();
    finish_on_device(&client.db, message_id, result)?;
    // Making it takes time, and the minute counts from the sending.
    let _ = announce(client, message_id, now + elapsed(started)).await;
    Ok(failure)
}

fn elapsed(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// How long to wait before sharing the same result again.
const SHARE_AGAIN: Duration = Duration::from_secs(5);

/// Tells the others how it went with a voice message sent from this phone,
/// within the minute: the brief, or that none is coming. What does not get
/// through for lack of a connection is sent again until the minute is over.
pub async fn announce(client: &mut Client, message_id: i64, now: u64) -> Result<()> {
    let Some(message) = messages::get(&client.db, message_id)? else {
        return Ok(());
    };
    if !is_voice(&message) || !attachments::sent_from_here(&client.db, message_id)? {
        return Ok(());
    }
    let started = Instant::now();
    loop {
        let at = now + elapsed(started);
        let sent = match view(&client.db, message_id)?.state {
            _ if at.saturating_sub(message.sent_at) > WITHIN_MS => return Ok(()),
            BriefState::Ready => share(client, message_id, at).await,
            BriefState::Failed => send_no_brief(client, &message).await,
            _ => return Ok(()),
        };
        match sent {
            Err(error) if error.problem() == Some(crate::Problem::Unreachable) => {
                tokio::time::sleep(SHARE_AGAIN).await;
            }
            other => return other,
        }
    }
}

/// Runs the method on one recording.
async fn run(
    method: &BriefMethod,
    audio: &Audio,
    context: Vec<ContextItem>,
) -> std::result::Result<Brief, Failure> {
    let context = &context[..];
    match method {
        BriefMethod::Custom {
            transcription_address,
            transcription_key,
            transcription_model,
            summary_address,
            summary_key,
            summary_model,
        } => {
            flim_brief::openai::make(
                &flim_brief::openai::Settings {
                    transcription_address: transcription_address.clone(),
                    transcription_key: transcription_key.clone(),
                    transcription_model: transcription_model.clone(),
                    summary_address: summary_address.clone(),
                    summary_key: summary_key.clone(),
                    summary_model: summary_model.clone(),
                    summary_extra: None,
                    system_message: flim_brief::openai::CUSTOM_SERVER_SYSTEM_MESSAGE.into(),
                },
                audio,
                context,
            )
            .await
        }
        BriefMethod::Flim { code, address } => {
            flim_brief::service::make(
                address,
                code,
                audio,
                &flim_brief::wire::BriefRequest {
                    context: context.to_vec(),
                    duration_seconds: flim_brief::audio_seconds(&audio.bytes),
                },
            )
            .await
        }
    }
}

/// The check of decision 024: the method makes a brief of a short sample
/// recording that the app brings along. Nothing is stored or sent.
pub async fn check_method(
    sample_path: &str,
    content_type: &str,
    method: &BriefMethod,
) -> Result<MethodCheck> {
    let audio = Audio {
        bytes: std::fs::read(sample_path)?,
        content_type: content_type.to_owned(),
    };
    Ok(match run(method, &audio, Vec::new()).await {
        Ok(brief) => {
            let brief = brief.limited();
            MethodCheck::Worked {
                title: brief.title,
                summary: brief.summary,
            }
        }
        Err(failure) => MethodCheck::Failed {
            failure: failure.into(),
        },
    })
}

/// What a method did with the sample recording (decision 024).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MethodCheck {
    /// The brief it made, to show.
    Worked {
        title: String,
        summary: String,
    },
    Failed {
        failure: BriefFailure,
    },
}

// ---- when to make one ----

/// The voice messages that should get a brief now, newest first, one at a time
/// (decision 023): new since Flim was last looked at, at most a month old, from
/// an accepted chat, and not waiting for the sender's version. One stays on the
/// list until it has been made or has failed, so that a stopped app goes on
/// with the same ones; what failed for lack of an answer or an allowance is
/// tried again, so the caller stops at such a failure until Flim is opened the
/// next time. With no method in use nothing is listed, and what there is by
/// then is left alone by a method set up later.
pub fn candidates(db: &Db, now: u64, method_in_use: bool) -> Result<Vec<i64>> {
    const VOICE: &str =
        "EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = m.id AND a.flags & 1)";
    const MADE_HERE: &str =
        "EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = m.id AND a.made_here)";
    let month_ago = now.saturating_sub(MONTH) as i64;
    let minute_ago = now.saturating_sub(WITHIN_MS) as i64;
    let transaction = db.transaction()?;
    let since: u64 = db
        .get("briefs:considered_until")?
        .and_then(|bytes| bytes.try_into().ok().map(u64::from_le_bytes))
        .unwrap_or(now);
    // Everything stored so far counts as considered after this: by the time of
    // the newest message, not by the clock, so that nothing arriving meanwhile
    // is skipped.
    let newest: i64 = db.run(|c| {
        c.query_row(
            "SELECT COALESCE(MAX(received_at), 0) FROM messages",
            [],
            |r| r.get(0),
        )
    })?;
    db.set(
        "briefs:considered_until",
        &since.max(newest as u64).to_le_bytes(),
    )?;
    if !method_in_use {
        db.run(|c| {
            c.execute(
                "DELETE FROM briefs WHERE state IN (?1, ?2) OR (state = ?3 AND server_at <= ?4)",
                params![NONE_COMING, WORKING, EXPECTED, minute_ago],
            )
        })?;
        transaction.commit()?;
        return Ok(Vec::new());
    }
    let listed = db.run(|c| {
        // New ones without the sender's mark are to be made, like those whose
        // sender says that none is coming.
        c.execute(
            &format!(
                "INSERT OR IGNORE INTO briefs (chat_id, sender, sent_at, state, seen_at)
                 SELECT m.chat_id, m.sender, m.sent_at, ?1, ?2 FROM messages m
                 JOIN chats ON chats.id = m.chat_id AND chats.accepted
                 WHERE m.received_at > ?3 AND m.sent_at >= ?4 AND NOT m.deleted AND m.kind = 0
                   AND {VOICE} AND NOT {MADE_HERE}"
            ),
            params![NONE_COMING, now as i64, since as i64, month_ago],
        )?;
        c.prepare(&format!(
            "SELECT m.id FROM briefs b
             JOIN messages m ON m.chat_id = b.chat_id AND m.sender = b.sender AND m.sent_at = b.sent_at
             JOIN chats ON chats.id = m.chat_id AND chats.accepted
             WHERE m.sent_at >= ?1 AND NOT m.deleted AND m.kind = 0 AND {VOICE}
               AND (b.state = ?2 OR (NOT {MADE_HERE} AND (b.state = ?3
                 OR (b.state = ?4 AND b.server_at <= ?5)
                 OR (b.state = ?6 AND b.failure IN (?7, ?8)))))
             ORDER BY m.sent_at DESC"
        ))?
        .query_map(
            params![
                month_ago,
                WORKING,
                NONE_COMING,
                EXPECTED,
                minute_ago,
                FAILED,
                BriefFailure::NoAnswer.code(),
                BriefFailure::AllowanceUsedUp.code()
            ],
            |r| r.get(0),
        )?
        .collect()
    })?;
    transaction.commit()?;
    Ok(listed)
}

// ---- what is shared ----

/// Who is in the chat besides the user.
fn others(db: &Db, chat: &ChatId) -> Result<Vec<ServiceId>> {
    let own = own_id(db)?;
    Ok(match chat {
        ChatId::Contact(id) => vec![*id],
        ChatId::Group(_) => crate::group_state::load(db, chat)?
            .map(|group| {
                group
                    .members
                    .iter()
                    .filter(|member| member.id != own)
                    .filter_map(|member| ServiceId::parse_from_service_id_string(&member.id))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn everyone_uses_flim(db: &Db, chat: &ChatId, now: u64) -> Result<bool> {
    crate::automatic::chat_uses_flim(db, chat, &others(db, chat)?, now)
}

/// The text of the visible reply (decision 023).
pub fn visible_text(heading: &str, title: &str, summary: &str) -> Option<String> {
    let (title, summary) = (cut(title, TITLE_MAX), cut(summary, SUMMARY_MAX));
    let parts: Vec<&str> = [title.as_str(), summary.as_str()]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }
    Some(format!("{heading}\n\n{}", parts.join("\n\n")))
}

const HEADING: &str = "briefs:heading";

/// The first line of the visible reply, in the language of the app, which
/// gives it at each start.
pub fn set_heading(db: &Db, text: &str) -> Result<()> {
    Ok(db.set(HEADING, text.as_bytes())?)
}

fn heading(db: &Db) -> Result<String> {
    db.get(HEADING)?
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or(Error::Invalid("no heading for the visible summary"))
}

/// The question about visible summaries (decision 023). Asked when the summary
/// is ready, not when the voice message is sent.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct Question {
    pub message_id: i64,
    pub title: String,
    pub summary: String,
}

/// Whether to ask now: the setting is Ask, someone in the chat is not known to
/// use Flim, and the summary is ready within the minute.
pub fn question(db: &Db, message_id: i64, now: u64) -> Result<Option<Question>> {
    let Some(message) = messages::get(db, message_id)?.filter(is_voice) else {
        return Ok(None);
    };
    if !attachments::sent_from_here(db, message_id)? {
        return Ok(None);
    }
    let Some(row) = row(db, &message.chat_id, &message.sender, message.sent_at)? else {
        return Ok(None);
    };
    let chat = ChatId::parse(&message.chat_id)?;
    let in_time = now.saturating_sub(message.sent_at) <= WITHIN_MS;
    if row.state != READY
        || row.shared_visible
        || !in_time
        || settings::get(db)?.send_summaries != SummaryChoice::Ask
        || everyone_uses_flim(db, &chat, now)?
        || visible_text("", &row.title, &row.summary).is_none()
    {
        return Ok(None);
    }
    Ok(Some(Question {
        message_id,
        title: row.title,
        summary: row.summary,
    }))
}

/// The user's answer: "Send summaries" sends this one and turns the setting
/// on; "Don't send" turns it off.
pub async fn answer(client: &mut Client, message_id: i64, send: bool, now: u64) -> Result<()> {
    let mut mine = settings::get(&client.db)?;
    mine.send_summaries = if send {
        SummaryChoice::On
    } else {
        SummaryChoice::Off
    };
    settings::set(&client.db, &mine)?;
    if send {
        share_visible(client, message_id, now).await?;
    }
    Ok(())
}

async fn send_no_brief(client: &mut Client, message: &StoredMessage) -> Result<()> {
    let chat = ChatId::parse(&message.chat_id)?;
    // Only people with Flim wait for one.
    let anyone = others(&client.db, &chat)?
        .iter()
        .try_fold(false, |any, id| {
            Ok::<_, Error>(any || crate::automatic::is_flim_user(&client.db, id, messages::now())?)
        })?;
    if !anyone {
        return Ok(());
    }
    let mut data = FlimData::new();
    data.no_brief = Some(NoBrief {
        target: message.sent_at,
    });
    crate::send::send_hidden_field(client, &chat, data.encode_to_vec()).await
}

/// Shares the brief of the user's own voice message by itself: a hidden message
/// for people with Flim, and, if everyone is not known to use Flim and the
/// setting is on, one visible reply as well. Only within a minute of sending.
pub async fn share(client: &mut Client, message_id: i64, now: u64) -> Result<()> {
    let Some(message) =
        messages::get(&client.db, message_id)?.filter(|m| m.outgoing && is_voice(m))
    else {
        return Ok(());
    };
    let Some(row) = row(
        &client.db,
        &message.chat_id,
        &message.sender,
        message.sent_at,
    )?
    else {
        return Ok(());
    };
    if row.state != READY || now.saturating_sub(message.sent_at) > WITHIN_MS {
        return Ok(());
    }
    let chat = ChatId::parse(&message.chat_id)?;
    let uses_flim = everyone_uses_flim(&client.db, &chat, now)?;
    let visible = !uses_flim && settings::get(&client.db)?.send_summaries == SummaryChoice::On;
    if visible && !row.shared_visible && send_visible(client, &message, &row).await? {
        return Ok(());
    }
    if !row.shared_hidden && !row.shared_visible {
        let mut data = FlimData::new();
        data.brief = Some(brief_data(&message, &row));
        crate::send::send_hidden_field(client, &chat, data.encode_to_vec()).await?;
        client.db.run(|c| {
            c.execute(
                "UPDATE briefs SET shared_hidden = 1 WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3",
                params![message.chat_id, message.sender, message.sent_at as i64],
            )
        })?;
    }
    Ok(())
}

fn brief_data(message: &StoredMessage, row: &Row) -> BriefData {
    BriefData {
        target: message.sent_at,
        title: cut(&row.title, TITLE_MAX),
        summary: cut(&row.summary, SUMMARY_MAX),
        transcript: row.transcript.clone(),
    }
    .fitted()
}

/// Sends the visible reply. Returns whether anything was sent.
async fn send_visible(client: &mut Client, message: &StoredMessage, row: &Row) -> Result<bool> {
    let Some(text) = visible_text(&heading(&client.db)?, &row.title, &row.summary) else {
        return Ok(false);
    };
    let chat = ChatId::parse(&message.chat_id)?;
    let mut data = FlimData::new();
    data.brief = Some(brief_data(message, row));
    let sent_at = crate::send::send_reply_to(
        client,
        &chat,
        &text,
        &message.sender,
        message.sent_at,
        data.encode_to_vec(),
    )
    .await?;
    client.db.run(|c| {
        c.execute(
            "UPDATE briefs SET shared_visible = ?4 WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3",
            params![message.chat_id, message.sender, message.sent_at as i64, sent_at as i64],
        )
    })?;
    Ok(true)
}

/// "Share summary" in the message menu: sends the visible reply for one of the
/// user's own voice messages that has a result, at any time.
pub async fn share_visible(client: &mut Client, message_id: i64, _now: u64) -> Result<()> {
    let message = messages::get(&client.db, message_id)?
        .filter(|m| m.outgoing && is_voice(m))
        .ok_or(Error::Invalid("not your voice message"))?;
    let row = row(
        &client.db,
        &message.chat_id,
        &message.sender,
        message.sent_at,
    )?
    .filter(|r| r.state == READY)
    .ok_or(Error::Invalid("no summary"))?;
    // One is enough, also when the question was answered at the same time.
    if !row.shared_visible {
        send_visible(client, &message, &row).await?;
    }
    Ok(())
}

/// When the visible reply to a voice message was sent, if it was. It is
/// deleted for everyone with its voice message.
pub(crate) fn visible_reply_at(db: &Db, message: &StoredMessage) -> Result<Option<u64>> {
    Ok(db
        .run(|c| {
            c.query_row(
                "SELECT shared_visible FROM briefs
             WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3 AND shared_visible != 0",
                params![message.chat_id, message.sender, message.sent_at as i64],
                |r| r.get::<_, i64>(0),
            )
            .optional()
        })?
        .map(|at| at as u64))
}

/// Whether `message` is a voice message that carries the mark.
pub(crate) fn expected_for(db: &Db, message: &StoredMessage) -> Result<bool> {
    Ok(is_voice(message) && message.outgoing && method_in_use(db)?)
}

const METHOD: &str = "briefs:method";

/// Which kind of method is in use, as the app has told the core: only so that
/// voice messages are marked and received ones are made. Nothing secret.
pub fn set_method_in_use(db: &Db, in_use: bool) -> Result<()> {
    if method_in_use(db)? != in_use {
        // What is in Flim by now is left alone by a method set up later.
        candidates(db, messages::now(), false)?;
    }
    Ok(db.set(METHOD, if in_use { b"1" } else { b"0" })?)
}

pub fn method_in_use(db: &Db) -> Result<bool> {
    Ok(db.get(METHOD)?.is_some_and(|value| value == b"1"))
}

/// What a notification of a voice message may say and whether it should wait
/// (decision 020): the title if there is one, and whether the sender's version
/// is still expected for up to 20 seconds from when this phone first saw the
/// message, and not after the minute since Signal's server got it.
pub(crate) fn for_notice(
    db: &Db,
    message: &StoredMessage,
    now: u64,
) -> Result<(Option<String>, bool)> {
    let Some(row) = row(db, &message.chat_id, &message.sender, message.sent_at)? else {
        return Ok((None, false));
    };
    let title = (row.state == READY && !row.title.is_empty()).then(|| row.title.clone());
    let waits =
        row.state == EXPECTED && now < row.seen_at + 20_000 && now < row.server_at + WITHIN_MS;
    Ok((title, waits))
}

/// One message of the chat as text, for a method on the phone itself.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BriefContext {
    pub reply_target: bool,
    pub sender: String,
    pub text: String,
}

impl From<BriefContext> for ContextItem {
    fn from(item: BriefContext) -> Self {
        Self {
            reply_target: item.reply_target,
            sender: item.sender,
            text: item.text,
        }
    }
}

/// A title and a summary, as a model on the phone gives them.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BriefTexts {
    pub title: String,
    pub summary: String,
}

impl From<ContextItem> for BriefContext {
    fn from(item: ContextItem) -> Self {
        Self {
            reply_target: item.reply_target,
            sender: item.sender,
            text: item.text,
        }
    }
}

/// What a method on the phone itself needs to make a brief.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct OnDeviceJob {
    /// A decrypted copy: remove it with `attachment_close` when done.
    pub audio_path: String,
    pub context: Vec<BriefContext>,
}

/// What a method gives back.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct BriefResult {
    pub title: String,
    pub summary: String,
    pub transcript: String,
}

impl From<BriefResult> for Brief {
    fn from(result: BriefResult) -> Self {
        Self {
            title: result.title,
            summary: result.summary,
            transcript: result.transcript,
        }
    }
}

/// The answer of Flim's service to an invitation code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum CodeStatus {
    Valid,
    Unknown,
    Revoked,
    /// The service could not be asked.
    Failed {
        failure: BriefFailure,
    },
}

/// Asks Flim's service whether an invitation code is in use, without sending a
/// voice message (decision 024).
pub async fn check_code(address: &str, code: &str) -> Result<CodeStatus> {
    use flim_brief::wire::CodeState;
    Ok(match flim_brief::service::check(address, code).await {
        Ok(CodeState::Valid) => CodeStatus::Valid,
        Ok(CodeState::Unknown) => CodeStatus::Unknown,
        Ok(CodeState::Revoked) => CodeStatus::Revoked,
        Err(failure) => CodeStatus::Failed {
            failure: failure.into(),
        },
    })
}
