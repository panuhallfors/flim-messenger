// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Sending text and hidden messages.

use libsignal_protocol::ServiceId;
use libsignal_service::{
    content::{ContentBody, DataMessage, GroupContextV2},
    proto::{EditMessage, data_message::PollCreate},
    sender::MessageSenderError,
};
use prost::Message;
use rusqlite::params;

use crate::{
    Error, Result,
    client::Client,
    db::Db,
    flim_data::{FlimData, MAX_SIZE},
    groups,
    link_preview::Preview,
    messages::{self, ChatId, MessageKind, MessageState, Quote, StoredMessage},
};

pub use crate::messages::now;

/// What to send: a message, or a new text for one sent earlier.
enum Payload {
    Message(DataMessage),
    Edit { target: u64, message: DataMessage },
}

/// Writes a message and sends it. The message is kept first, so that one
/// written without a connection stays, and goes when [`send_pending`] is
/// called with a connection (decision 012).
pub async fn send_text(client: &mut Client, chat: &ChatId, text: &str) -> Result<()> {
    write_text(client, chat, text, None, None)?;
    // Text has no files to upload, so no folder is read.
    send_pending(client, std::path::Path::new("")).await
}

/// Keeps a text message to send, with the message it replies to, if any.
/// Returns the stored message: sending, until [`send_pending`] has sent it.
pub fn write_text(
    client: &Client,
    chat: &ChatId,
    text: &str,
    reply_to: Option<i64>,
    preview: Option<Preview>,
) -> Result<StoredMessage> {
    if text.is_empty() {
        return Err(Error::Invalid("empty message"));
    }
    write_message(client, chat, text, reply_to, preview, None)
}

/// Keeps a poll to send (decision 016): a question and 2 to 10 choices.
pub fn write_poll(
    client: &Client,
    chat: &ChatId,
    question: &str,
    options: &[String],
    allow_multiple: bool,
) -> Result<StoredMessage> {
    crate::shared::check_new_poll(question, options)?;
    let transaction = client.db.transaction()?;
    let message = write_message(client, chat, question, None, None, None)?;
    client.db.run(|c| {
        c.execute(
            "UPDATE messages SET kind = ?1 WHERE id = ?2",
            params![MessageKind::Poll as u8, message.id],
        )
    })?;
    crate::shared::poll_kept(&client.db, message.id, allow_multiple, options)?;
    transaction.commit()?;
    messages::get(&client.db, message.id)?.ok_or(Error::Invalid("no such message"))
}

/// Keeps a contact card to send (decision 016).
pub fn write_contact(
    client: &Client,
    chat: &ChatId,
    card: &crate::shared::ContactCard,
) -> Result<StoredMessage> {
    let name = card.display_name();
    if name.is_empty() {
        return Err(Error::Invalid("a contact card needs a name"));
    }
    let transaction = client.db.transaction()?;
    let message = write_message(client, chat, &name, None, None, None)?;
    client.db.run(|c| {
        c.execute(
            "UPDATE messages SET kind = ?1 WHERE id = ?2",
            params![MessageKind::Contact as u8, message.id],
        )
    })?;
    crate::shared::card_kept(&client.db, message.id, card)?;
    transaction.commit()?;
    messages::get(&client.db, message.id)?.ok_or(Error::Invalid("no such message"))
}

/// Keeps a place to send, as a Google Maps link that works on every phone and
/// computer (decision 016). The app may add a picture of the map.
pub fn write_location(
    client: &Client,
    chat: &ChatId,
    latitude: f64,
    longitude: f64,
    reply_to: Option<i64>,
) -> Result<StoredMessage> {
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(Error::Invalid("not a place"));
    }
    let link = format!("https://www.google.com/maps?q={latitude:.6},{longitude:.6}");
    write_text(client, chat, &link, reply_to, None)
}

/// Keeps a copy of a message in another chat to send (decision 012). What
/// was quoted, edited or previewed does not come along, and neither does what
/// can be seen once or has not been fetched. A poll cannot be forwarded.
pub fn forward(
    client: &Client,
    folder: &std::path::Path,
    message_id: i64,
    chat: &ChatId,
) -> Result<StoredMessage> {
    let original =
        messages::get(&client.db, message_id)?.ok_or(Error::Invalid("no such message"))?;
    if original.deleted
        || original.view_once
        || original.state == MessageState::Failed
        || !matches!(original.kind, MessageKind::Text | MessageKind::Contact)
    {
        return Err(Error::Invalid("this message cannot be forwarded"));
    }
    if original.kind == MessageKind::Contact {
        let card =
            crate::shared::card(&client.db, message_id)?.ok_or(Error::Invalid("no such card"))?;
        return write_contact(client, chat, &card);
    }
    if original.attachments.is_empty() {
        return write_text(client, chat, &original.body, None, None);
    }
    // The files are read from the core's own copies and written out again for
    // `write_media`, which takes its own copy and cleans pictures.
    let mut copies = Vec::new();
    let mut files = Vec::new();
    let result = (|| {
        for (position, attachment) in original.attachments.iter().enumerate() {
            let bytes = crate::attachments::contents(&client.db, folder, attachment.id)?
                .ok_or(Error::Invalid("a file has not been fetched"))?;
            let path = folder.join(format!("forward-{message_id}-{position}"));
            std::fs::write(&path, bytes)?;
            copies.push(path.clone());
            files.push(OutgoingFile {
                path: path.to_string_lossy().into_owned(),
                content_type: attachment.content_type.clone(),
                file_name: attachment.file_name.clone(),
                voice_message: attachment.voice_message,
                width: attachment.width,
                height: attachment.height,
            });
        }
        write_media(
            client,
            chat,
            &original.body,
            None,
            Media {
                files: &files,
                folder,
                view_once: false,
            },
        )
    })();
    for copy in copies {
        let _ = std::fs::remove_file(copy);
    }
    result
}

/// The user's vote in a poll: the positions of the choices, none to take it back.
pub async fn send_vote(client: &mut Client, id: i64, indexes: &[u32]) -> Result<()> {
    let poll = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    let chat = ChatId::parse(&poll.chat_id)?;
    let own = client.own_service_id();
    let own_text = own.service_id_string();
    let count = crate::shared::check_vote(&client.db, id, &own_text, indexes)?;
    let author = ServiceId::parse_from_service_id_string(&poll.sender)
        .ok_or(Error::Invalid("no such author"))?;
    let data = DataMessage {
        poll_vote: Some(libsignal_service::proto::data_message::PollVote {
            target_author_aci_binary: Some(author.raw_uuid().into_bytes().to_vec()),
            target_sent_timestamp: Some(poll.sent_at),
            option_indexes: indexes.to_vec(),
            vote_count: Some(count),
        }),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(client, &chat, Payload::Message(data), now(), false).await?;
    crate::shared::vote_cast(&client.db, id, &own_text, count, indexes)
}

/// The author closes their poll: no more votes.
pub async fn send_close_poll(client: &mut Client, id: i64) -> Result<()> {
    let poll = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if !poll.outgoing || poll.kind != MessageKind::Poll {
        return Err(Error::NotAllowed);
    }
    let chat = ChatId::parse(&poll.chat_id)?;
    let data = DataMessage {
        poll_terminate: Some(libsignal_service::proto::data_message::PollTerminate {
            target_sent_timestamp: Some(poll.sent_at),
        }),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(client, &chat, Payload::Message(data), now(), false).await?;
    crate::shared::closed(&client.db, id)
}

/// A file the user chose or made: the app has put it at `path`, and the core
/// keeps its own copy.
#[derive(Clone, uniffi::Record)]
pub struct OutgoingFile {
    pub path: String,
    pub content_type: String,
    pub file_name: Option<String>,
    pub voice_message: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// How a message with files is sent (decisions 016 and 017).
pub struct Media<'a> {
    pub files: &'a [OutgoingFile],
    pub folder: &'a std::path::Path,
    pub view_once: bool,
}

/// The most files in one message.
const MOST_FILES: usize = 32;

/// Keeps a message with files to send. Pictures lose where they were taken;
/// a picture in a format that cannot be made clean here is refused, and the
/// app converts it first.
pub fn write_media(
    client: &Client,
    chat: &ChatId,
    caption: &str,
    reply_to: Option<i64>,
    media: Media<'_>,
) -> Result<StoredMessage> {
    let files = media.files;
    if files.is_empty() || files.len() > MOST_FILES {
        return Err(Error::Invalid("number of files"));
    }
    if media.view_once
        && (files.len() != 1
            || !(files[0].content_type.starts_with("image/")
                || files[0].content_type.starts_with("video/")))
    {
        return Err(Error::Invalid("view once needs one photo or video"));
    }
    if files.iter().any(|file| file.voice_message)
        && (files.len() != 1 || !files[0].content_type.starts_with("audio/"))
    {
        return Err(Error::Invalid("a voice message is one audio file"));
    }
    // Everything is read and made clean before anything is stored.
    let mut prepared = Vec::new();
    for file in files {
        let bytes = std::fs::read(&file.path)?;
        if bytes.len() as u64 > crate::attachments::MAX_IN_MEMORY {
            return Err(Error::Invalid("attachment too large"));
        }
        let bytes = if file.content_type.starts_with("image/") {
            crate::media::strip_metadata(&file.content_type, &bytes)?
        } else {
            bytes
        };
        prepared.push((bytes.len(), crate::attachments::seal(bytes)));
    }
    // The message and its files together, so that it is never sent without them
    // and a sweep does not take a file that is about to be listed.
    let transaction = client.db.transaction()?;
    let message = write_message(client, chat, caption, reply_to, None, Some(media.view_once))?;
    for (position, (file, (size, sealed))) in files.iter().zip(&prepared).enumerate() {
        let name = crate::attachments::keep(media.folder, sealed)?;
        let kept = (name.as_str(), &sealed.key);
        crate::attachments::add_local(&client.db, message.id, position, kept, file, *size)?;
    }
    transaction.commit()?;
    messages::get(&client.db, message.id)?.ok_or(Error::Invalid("no such message"))
}

fn write_message(
    client: &Client,
    chat: &ChatId,
    text: &str,
    reply_to: Option<i64>,
    preview: Option<Preview>,
    view_once: Option<bool>,
) -> Result<StoredMessage> {
    // The group's rules decide, so that nothing is sent that Signal would refuse.
    if let ChatId::Group(_) = chat
        && let Some(group) = crate::group_state::load(&client.db, chat)?
        && !crate::group_state::permissions(&group, &client.own_service_id().service_id_string())
            .can_send
    {
        return Err(Error::NotAllowed);
    }
    let quote = match reply_to {
        Some(id) => {
            let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
            if target.deleted
                || target.kind == MessageKind::Event
                || target.state == MessageState::Failed
            {
                return Err(Error::Invalid("this message cannot be replied to"));
            }
            Some(Quote {
                author: target.sender,
                sent_at: target.sent_at,
                body: target.body,
            })
        }
        None => None,
    };
    let (timer, _) = messages::expire_timer(&client.db, chat)?;
    let sent_at = unused_time(client, chat)?;
    let mut stored = StoredMessage {
        id: 0,
        chat_id: chat.to_text(),
        sender: client.own_service_id().service_id_string(),
        sent_at,
        received_at: sent_at,
        outgoing: true,
        kind: MessageKind::Text,
        body: text.to_owned(),
        expires_in: timer,
        // It runs from when Signal has accepted it.
        expire_start: None,
        state: MessageState::Sending,
        quote,
        preview,
        attachments: Vec::new(),
        view_once: view_once.unwrap_or(false),
        edited: false,
        deleted: false,
        read: true,
    };
    stored.id = messages::insert(&client.db, &stored, None)?
        .ok_or(Error::Invalid("message already written"))?;
    Ok(stored)
}

/// A time for a new message that no message of the user's in the chat has.
fn unused_time(client: &Client, chat: &ChatId) -> Result<u64> {
    let own = client.own_service_id().service_id_string();
    let mut at = now();
    while messages::find(&client.db, &chat.to_text(), &own, at)?.is_some() {
        at += 1;
    }
    Ok(at)
}

/// How long a message is tried again after the connection failed (decision
/// 012), in milliseconds.
const RETRY_FOR: u64 = 24 * 60 * 60 * 1000;

/// Sends the messages that are waiting, oldest first. What keeps Flim from
/// using Signal at all leaves them waiting, for up to a day; any other refusal marks one as not
/// sent, and the next ones are still tried.
pub async fn send_pending(client: &mut Client, files: &std::path::Path) -> Result<()> {
    let mut held_back = false;
    for message in messages::sending(&client.db)? {
        let chat = ChatId::parse(&message.chat_id)?;
        // A verified person whose number changed needs a confirmation first.
        if crate::safety::needs_confirmation(&client.db, &chat)? {
            held_back = true;
            continue;
        }
        // The files go up first, once each.
        let uploaded = upload_files(client, &message, files).await;
        // A poll or a card says what it is in its own field, not in the text.
        let own_kind = message.kind != MessageKind::Text;
        let data = DataMessage {
            body: (!own_kind).then(|| message.body.clone()),
            poll_create: poll_to_send(&client.db, &message)?,
            contact: card_to_send(&client.db, &message)?,
            attachments: crate::attachments::pointers_of(&client.db, message.id)?,
            is_view_once: message.view_once.then_some(true),
            quote: message.quote.as_ref().map(|quote| {
                libsignal_service::proto::data_message::Quote {
                    id: Some(quote.sent_at),
                    author_aci: Some(quote.author.clone()),
                    text: Some(quote.body.clone()),
                    r#type: Some(
                        libsignal_service::proto::data_message::quote::Type::Normal as i32,
                    ),
                    ..Default::default()
                }
            }),
            preview: message
                .preview
                .iter()
                .map(|preview| libsignal_service::proto::Preview {
                    url: Some(preview.url.clone()),
                    title: Some(preview.title.clone()),
                    description: Some(preview.description.clone()),
                    ..Default::default()
                })
                .collect(),
            profile_key: Some(client.account.profile_key.to_vec()),
            flim_data: Some(
                own_flim_data(
                    client,
                    &chat,
                    crate::briefs::expected_for(&client.db, &message)?,
                )
                .await?,
            ),
            ..DataMessage::default()
        };
        let outcome = match uploaded {
            Ok(()) => deliver(client, &chat, Payload::Message(data), message.sent_at, true).await,
            Err(error) => Err(error),
        };
        match outcome {
            Ok(timer) => {
                messages::set_state(&client.db, message.id, MessageState::Sent, timer)?;
                // Only when Signal has accepted it, and only a new message
                // rings (decision 022). A ring that fails is not repeated.
                let _ = crate::doorbell::ring(&client.db, &chat).await;
            }
            Err(error) if error.problem().is_some() => {
                if now().saturating_sub(message.sent_at) > RETRY_FOR {
                    messages::set_state(
                        &client.db,
                        message.id,
                        MessageState::Failed,
                        message.expires_in,
                    )?;
                }
                return Err(error);
            }
            Err(error) => {
                tracing::warn!(kind = ?std::mem::discriminant(&error), "message not sent");
                messages::set_state(
                    &client.db,
                    message.id,
                    MessageState::Failed,
                    message.expires_in,
                )?;
            }
        }
    }
    if held_back {
        return Err(Error::SafetyNumberChanged);
    }
    Ok(())
}

fn poll_to_send(db: &Db, message: &StoredMessage) -> Result<Option<PollCreate>> {
    if message.kind != MessageKind::Poll {
        return Ok(None);
    }
    let own = message.sender.as_str();
    let view = crate::shared::poll(db, message.id, own)?.ok_or(Error::Invalid("not a poll"))?;
    Ok(Some(PollCreate {
        question: Some(view.question),
        allow_multiple: Some(view.allow_multiple),
        options: view.options.into_iter().map(|option| option.text).collect(),
    }))
}

fn card_to_send(
    db: &Db,
    message: &StoredMessage,
) -> Result<Vec<libsignal_service::proto::data_message::Contact>> {
    if message.kind != MessageKind::Contact {
        return Ok(Vec::new());
    }
    let card = crate::shared::card(db, message.id)?.ok_or(Error::Invalid("not a card"))?;
    Ok(vec![card.to_proto()])
}

/// Uploads the files of a message that have not gone up yet.
async fn upload_files(
    client: &mut Client,
    message: &StoredMessage,
    folder: &std::path::Path,
) -> Result<()> {
    for file in crate::attachments::to_upload(&client.db, message.id)? {
        let bytes = crate::attachments::contents(&client.db, folder, file.id)?
            .ok_or(Error::Invalid("file to send"))?;
        let spec = libsignal_service::sender::AttachmentSpec {
            content_type: file.content_type,
            length: bytes.len(),
            file_name: file.file_name,
            voice_note: Some(file.flags & crate::attachments::VOICE_MESSAGE != 0),
            width: file.width,
            height: file.height,
            ..Default::default()
        };
        let pointer = client
            .sender()
            .await?
            .upload_attachment(spec, bytes, &mut rand::rng())
            .await
            .map_err(MessageSenderError::from)?;
        crate::attachments::uploaded(&client.db, file.id, &pointer)?;
    }
    Ok(())
}

/// Makes a message that was not sent wait to be sent again.
pub fn retry(client: &Client, id: i64) -> Result<()> {
    messages::retry(&client.db, id)
}

/// Reacts to a message with an emoji, or takes the reaction back (`None`).
pub async fn send_reaction(client: &mut Client, id: i64, emoji: Option<&str>) -> Result<()> {
    let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if target.deleted || target.kind == MessageKind::Event || target.state == MessageState::Sending
    {
        return Err(Error::Invalid("this message cannot be reacted to"));
    }
    let chat = ChatId::parse(&target.chat_id)?;
    let own = client.own_service_id();
    let at = now();
    // A reaction to "the same" emoji again takes it back.
    let current = messages::reactions(&client.db, &target)?
        .into_iter()
        .find(|reaction| reaction.reactor == own.service_id_string())
        .map(|reaction| reaction.emoji);
    let emoji = emoji.filter(|emoji| Some(*emoji) != current.as_deref());
    let removing = emoji.is_none();
    let Some(shown) = emoji.map(str::to_owned).or(current) else {
        return Ok(());
    };
    let data = DataMessage {
        reaction: Some(libsignal_service::proto::data_message::Reaction {
            emoji: Some(shown),
            remove: Some(removing),
            target_author_aci: Some(target.sender.clone()),
            target_sent_timestamp: Some(target.sent_at),
            ..Default::default()
        }),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(client, &chat, Payload::Message(data), at, false).await?;
    crate::conversation::react(
        &client.db,
        &chat,
        &own.service_id_string(),
        &target.sender,
        target.sent_at,
        emoji,
        at,
    )
}

/// Replaces the text of one of the user's own messages.
pub async fn send_edit(client: &mut Client, id: i64, text: &str) -> Result<()> {
    let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if !target.outgoing
        || target.deleted
        || target.kind != MessageKind::Text
        || target.state == MessageState::Sending
        || target.state == MessageState::Failed
        || text.is_empty()
    {
        return Err(Error::Invalid("this message cannot be edited"));
    }
    let chat = ChatId::parse(&target.chat_id)?;
    let data = DataMessage {
        body: Some(text.to_owned()),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(
        client,
        &chat,
        Payload::Edit {
            target: target.sent_at,
            message: data.clone(),
        },
        now(),
        true,
    )
    .await?;
    crate::conversation::edit_stored(&client.db, &target, text)
}

/// Takes one of the user's own messages back from everyone.
pub async fn send_delete_for_everyone(client: &mut Client, id: i64) -> Result<()> {
    let target = messages::get(&client.db, id)?.ok_or(Error::Invalid("no such message"))?;
    if !target.outgoing || target.state == MessageState::Sending {
        return Err(Error::Invalid(
            "this message cannot be deleted for everyone",
        ));
    }
    let chat = ChatId::parse(&target.chat_id)?;
    if target.state != MessageState::Failed {
        // The visible summary of a voice message goes with it (decision 023).
        let summary = crate::briefs::visible_reply_at(&client.db, &target)?;
        for sent_at in summary.into_iter().chain([target.sent_at]) {
            let data = DataMessage {
                delete: Some(libsignal_service::proto::data_message::Delete {
                    target_sent_timestamp: Some(sent_at),
                }),
                profile_key: Some(client.account.profile_key.to_vec()),
                ..DataMessage::default()
            };
            deliver(client, &chat, Payload::Message(data), now(), true).await?;
        }
    }
    crate::conversation::delete_for_everyone(&client.db, &chat, &target.sender, target.sent_at)
}

/// Adds what every message of the chat carries and sends it. Returns the timer
/// that was sent.
async fn deliver(
    client: &mut Client,
    chat: &ChatId,
    payload: Payload,
    timestamp: u64,
    urgent: bool,
) -> Result<u32> {
    let (timer, version) = messages::expire_timer(&client.db, chat)?;
    let (mut message, edit_of) = match payload {
        Payload::Message(message) => (message, None),
        Payload::Edit { target, message } => (message, Some(target)),
    };
    message.timestamp = Some(timestamp);
    message.required_protocol_version = Some(0);
    // Repeated as it is, so that no app reads the message as a change. A
    // message that is a change carries the new timer.
    if message.flags != Some(2) {
        message.expire_timer = Some(timer);
        message.expire_timer_version = Some(version);
    }

    let mut sent_timer = timer;
    let wrap = |message: DataMessage| -> ContentBody {
        match edit_of {
            Some(target) => ContentBody::EditMessage(EditMessage {
                target_sent_timestamp: Some(target),
                data_message: Some(message),
            }),
            None => ContentBody::DataMessage(message),
        }
    };
    match chat {
        ChatId::Contact(recipient) => {
            let mut sender = client.sender().await?;
            sender.set_urgent(urgent);
            sender
                .send_message(recipient, None, wrap(message), timestamp, false, false)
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
                .send_message_to_group(recipients, wrap(message), timestamp, false)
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

/// The hidden field of a message of ours: the token of this chat if it has
/// one, and the chat has been accepted. Strangers and blocked people learn
/// nothing (decision 021).
pub(crate) async fn own_flim_data(
    client: &mut Client,
    chat: &ChatId,
    brief_expected: bool,
) -> Result<Vec<u8>> {
    let mut data = FlimData::new();
    data.brief_expected = brief_expected;
    if !crate::chats::is_request(&client.db, chat)?
        && !crate::blocking::is_chat_blocked(&client.db, chat)?
    {
        data.doorbell_token = crate::doorbell::token_for_sending(&client.db, chat)?;
        // Set at the relay before anyone is given it.
        let _ = crate::doorbell::sync(client).await;
    }
    crate::automatic::sent_field(&client.db, chat, now())?;
    Ok(data.encode_to_vec())
}

/// Sends a reply to a message of `quote_author`, with this hidden field. The
/// reply is not kept as a message of its own: the app folds it into the voice
/// message it answers (decision 023). Returns when it was sent.
pub(crate) async fn send_reply_to(
    client: &mut Client,
    chat: &ChatId,
    text: &str,
    quote_author: &str,
    quote_sent_at: u64,
    flim_data: Vec<u8>,
) -> Result<u64> {
    let message = DataMessage {
        body: Some(text.to_owned()),
        quote: Some(libsignal_service::proto::data_message::Quote {
            id: Some(quote_sent_at),
            author_aci: Some(quote_author.to_owned()),
            r#type: Some(libsignal_service::proto::data_message::quote::Type::Normal as i32),
            ..Default::default()
        }),
        profile_key: Some(client.account.profile_key.to_vec()),
        flim_data: Some(flim_data),
        ..DataMessage::default()
    };
    let sent_at = now();
    deliver(client, chat, Payload::Message(message), sent_at, false).await?;
    crate::automatic::sent_field(&client.db, chat, now())?;
    Ok(sent_at)
}

/// Sends a message with nothing to display (decision 021).
pub async fn send_hidden(client: &mut Client, chat: &ChatId) -> Result<()> {
    let data = FlimData::new().encode_to_vec();
    send_hidden_field(client, chat, data).await?;
    crate::automatic::sent_field(&client.db, chat, now())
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

pub(crate) async fn send_hidden_field(
    client: &mut Client,
    chat: &ChatId,
    data: Vec<u8>,
) -> Result<()> {
    let message = DataMessage {
        flim_data: Some(data),
        ..DataMessage::default()
    };
    // Not urgent, so Signal does not wake phones for it.
    deliver(client, chat, Payload::Message(message), now(), false).await?;
    Ok(())
}

/// Marks what the user has read in a chat, up to a message's time, and tells
/// the user's other devices, so that they show it as read and start the timers
/// of disappearing messages (decisions 009 and 012). Read receipts to the
/// sender are not sent here: they depend on settings and on the chat having
/// been accepted (decisions 015 and 019).
pub async fn mark_read(client: &mut Client, chat: &ChatId, up_to: u64) -> Result<()> {
    note_read(&client.db, chat, up_to)?;
    send_reads(client).await
}

/// Marks what the user has read here, and keeps it until [`send_reads`] has
/// told the others, which needs a connection.
pub fn note_read(db: &Db, chat: &ChatId, up_to: u64) -> Result<()> {
    let transaction = db.transaction()?;
    for (sender, sent_at) in messages::mark_read(db, chat, up_to, now())? {
        db.run(|c| {
            c.execute(
                "INSERT OR IGNORE INTO unsent_reads (chat_id, sender, sent_at) VALUES (?1, ?2, ?3)",
                params![chat.to_text(), sender, sent_at as i64],
            )
        })?;
    }
    transaction.commit()
}

/// Tells the user's other devices, and the senders where they may know, what
/// was read here. What cannot be told now is told at the next call.
pub async fn send_reads(client: &mut Client) -> Result<()> {
    let unsent: Vec<(String, String, u64)> = client.db.run(|c| {
        c.prepare("SELECT chat_id, sender, sent_at FROM unsent_reads ORDER BY sent_at")?
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)? as u64))
            })?
            .collect()
    })?;
    if unsent.is_empty() {
        return Ok(());
    }
    let read: Vec<_> = unsent
        .iter()
        .map(
            |(_, sender, sent_at)| libsignal_service::proto::sync_message::Read {
                sender_aci: Some(sender.clone()),
                timestamp: Some(*sent_at),
                ..Default::default()
            },
        )
        .collect();
    client
        .sender()
        .await?
        .send_sync_message(libsignal_service::content::SyncMessage {
            read,
            ..libsignal_service::content::SyncMessage::with_padding(&mut rand::rng())
        })
        .await?;
    if crate::settings::in_force(&client.db)?.read_receipts {
        let mut by_sender: Vec<(ServiceId, Vec<u64>)> = Vec::new();
        for (chat, sender, sent_at) in &unsent {
            // Until a chat has been accepted nobody can tell it has been seen
            // (decision 015).
            if crate::chats::is_request(&client.db, &ChatId::parse(chat)?)? {
                continue;
            }
            let sent_at = *sent_at;
            let Some(sender) = ServiceId::parse_from_service_id_string(sender) else {
                continue;
            };
            match by_sender.iter_mut().find(|(id, _)| *id == sender) {
                Some((_, times)) => times.push(sent_at),
                None => by_sender.push((sender, vec![sent_at])),
            }
        }
        let mut sender = client.sender().await?;
        sender.set_urgent(false);
        for (recipient, times) in by_sender {
            if recipient == client.own_service_id() {
                continue;
            }
            let receipt = libsignal_service::proto::ReceiptMessage {
                r#type: Some(libsignal_service::proto::receipt_message::Type::Read as i32),
                timestamp: times,
            };
            let told = sender
                .send_message(
                    &recipient,
                    None,
                    ContentBody::ReceiptMessage(receipt),
                    now(),
                    false,
                    false,
                )
                .await
                .map_err(Error::from);
            // One person who cannot be told does not keep the rest waiting.
            if let Err(error) = told
                && error.problem().is_some()
            {
                return Err(error);
            }
        }
    }
    client.db.atomically(|c| {
        for (chat, sender, sent_at) in &unsent {
            c.execute(
                "DELETE FROM unsent_reads WHERE chat_id = ?1 AND sender = ?2 AND sent_at = ?3",
                params![chat, sender, *sent_at as i64],
            )?;
        }
        Ok(())
    })?;
    Ok(())
}

/// Tells a chat that the user started or stopped typing, if they send typing
/// indicators and the chat has been accepted.
pub async fn send_typing(client: &mut Client, chat: &ChatId, started: bool) -> Result<()> {
    if !crate::settings::in_force(&client.db)?.typing_indicators
        || crate::chats::is_request(&client.db, chat)?
        || crate::blocking::is_blocked(
            &client.db,
            match chat {
                ChatId::Contact(id) => *id,
                ChatId::Group(_) => client.own_service_id(),
            },
            chat,
        )?
    {
        return Ok(());
    }
    let at = now();
    let typing = libsignal_service::proto::TypingMessage {
        timestamp: Some(at),
        action: Some(if started {
            libsignal_service::proto::typing_message::Action::Started
        } else {
            libsignal_service::proto::typing_message::Action::Stopped
        } as i32),
        group_id: match chat {
            ChatId::Group(key) => Some(groups::group_id(key).to_vec()),
            ChatId::Contact(_) => None,
        },
    };
    match chat {
        ChatId::Contact(recipient) => {
            let mut sender = client.sender().await?;
            sender.set_urgent(false);
            sender
                .send_message(
                    recipient,
                    None,
                    ContentBody::TypingMessage(typing),
                    at,
                    false,
                    true,
                )
                .await?;
        }
        ChatId::Group(key) => {
            let own = client.own_service_id();
            let group = groups::fetch(client, key).await?;
            let recipients: Vec<_> = group
                .members
                .iter()
                .map(|member| ServiceId::from(member.aci))
                .filter(|id| *id != own)
                .map(|id| (id, None, false))
                .collect();
            let mut sender = client.sender().await?;
            sender.set_urgent(false);
            // Not delivered later: typing is only of use now.
            let _ = sender
                .send_message_to_group(recipients, ContentBody::TypingMessage(typing), at, true)
                .await;
        }
    }
    Ok(())
}

/// Sets how long messages last in a chat with one person; 0 turns it off. A
/// group's timer is a change to the group (decision 014).
pub async fn set_timer(client: &mut Client, chat: &ChatId, seconds: u32) -> Result<()> {
    if matches!(chat, ChatId::Group(_)) {
        return Err(Error::Invalid("a group's timer is changed with the group"));
    }
    let (current, version) = messages::expire_timer(&client.db, chat)?;
    if current == seconds {
        return Ok(());
    }
    let version = version + 1;
    let at = now();
    let message = DataMessage {
        flags: Some(2),
        expire_timer: Some(seconds),
        expire_timer_version: Some(version),
        profile_key: Some(client.account.profile_key.to_vec()),
        ..DataMessage::default()
    };
    deliver(client, chat, Payload::Message(message), at, true).await?;
    crate::conversation::timer_set(
        &client.db,
        chat,
        &client.own_service_id(),
        at,
        seconds,
        version,
    )
}

/// Tells the user's other devices that a voice message was listened to.
pub async fn send_viewed(client: &mut Client, sender: &str, sent_at: u64) -> Result<()> {
    let viewed = libsignal_service::proto::sync_message::Viewed {
        sender_aci: Some(sender.to_owned()),
        timestamp: Some(sent_at),
        ..Default::default()
    };
    client
        .sender()
        .await?
        .send_sync_message(libsignal_service::content::SyncMessage {
            viewed: vec![viewed],
            ..libsignal_service::content::SyncMessage::with_padding(&mut rand::rng())
        })
        .await?;
    Ok(())
}

/// Tells the user's other devices that a message that could be seen once was
/// opened.
pub async fn send_view_once_open(client: &mut Client, sender: &str, sent_at: u64) -> Result<()> {
    let open = libsignal_service::proto::sync_message::ViewOnceOpen {
        sender_aci: Some(sender.to_owned()),
        timestamp: Some(sent_at),
        ..Default::default()
    };
    client
        .sender()
        .await?
        .send_sync_message(libsignal_service::content::SyncMessage {
            content: Some(libsignal_service::proto::sync_message::Content::ViewOnceOpen(open)),
            ..libsignal_service::content::SyncMessage::with_padding(&mut rand::rng())
        })
        .await?;
    Ok(())
}
