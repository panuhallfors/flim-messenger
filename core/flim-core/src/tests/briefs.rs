// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Title, summary and transcript of a voice message (decision 023).

use flim_brief::Brief;
use libsignal_service::content::DataMessage;
use prost::Message;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::{
    Pair,
    media::{file, media_of, pointer},
    pair,
};
use crate::{
    briefs::{self, BriefFailure, BriefMethod, BriefState, WITHIN_MS},
    chats,
    flim_data::{BriefData, FlimData, NoBrief},
    messages,
    notify::{self, NoticeKind},
    send,
    settings::{self, SummaryChoice},
};

const SECOND: u64 = 1_000;

fn known(pair: &Pair) {
    chats::accepted(pair.db(), &pair.chat()).unwrap();
}

fn with(field: FlimData, extra: DataMessage) -> DataMessage {
    DataMessage {
        flim_data: Some(field.encode_to_vec()),
        ..extra
    }
}

fn voice() -> DataMessage {
    DataMessage {
        attachments: vec![pointer("audio/aac", 1)],
        ..DataMessage::default()
    }
}

fn brief_of(target: u64, title: &str) -> BriefData {
    BriefData {
        target,
        title: title.into(),
        summary: "Short and sweet.".into(),
        transcript: "The whole thing, word for word.".into(),
    }
}

fn hidden_brief(pair: &Pair, at: u64, brief: BriefData) {
    let mut data = FlimData::new();
    data.brief = Some(brief);
    pair.they_send(at, with(data, DataMessage::default()));
}

fn voice_id(pair: &Pair, at: u64) -> i64 {
    pair.stored(at).id
}

#[tokio::test]
async fn d023_a_brief_from_the_sender_is_attached_to_their_voice_message_also_if_it_comes_first() {
    let pair = pair().await;
    known(&pair);
    hidden_brief(&pair, 2_000, brief_of(1_000, "Friday plans"));
    pair.they_send(1_000, voice());
    let view = briefs::view(pair.db(), voice_id(&pair, 1_000)).unwrap();
    assert_eq!(view.state, BriefState::Ready);
    assert_eq!(
        (view.title.as_str(), view.summary.as_str()),
        ("Friday plans", "Short and sweet.")
    );
    assert_eq!(view.transcript, "The whole thing, word for word.");
    assert!(!view.made_here);
    // The hidden message shows nothing.
    assert_eq!(messages::recent(pair.db(), 10).unwrap().len(), 1);
}

#[tokio::test]
async fn d023_the_texts_are_cut_at_the_limits_and_the_first_result_is_kept() {
    let pair = pair().await;
    known(&pair);
    pair.they_send(1_000, voice());
    let mut long = brief_of(1_000, &"t".repeat(80));
    long.summary = "s".repeat(300);
    hidden_brief(&pair, 2_000, long);
    let id = voice_id(&pair, 1_000);
    let view = briefs::view(pair.db(), id).unwrap();
    assert_eq!(
        (view.title.chars().count(), view.summary.chars().count()),
        (40, 170)
    );
    // A later one is thrown away.
    hidden_brief(&pair, 3_000, brief_of(1_000, "Another"));
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().title.chars().count(),
        40
    );
}

#[tokio::test]
async fn d023_a_brief_about_a_voice_message_of_someone_else_is_ignored() {
    let pair = pair().await;
    known(&pair);
    // Their voice message, and a brief from the user's own account naming its time.
    pair.they_send(1_000, voice());
    let mut data = FlimData::new();
    data.brief = Some(brief_of(1_000, "Not yours"));
    let content = libsignal_service::content::Content {
        metadata: super::conversation::metadata(pair.own(), 2_000),
        body: libsignal_service::content::ContentBody::DataMessage(DataMessage {
            timestamp: Some(2_000),
            flim_data: Some(data.encode_to_vec()),
            ..DataMessage::default()
        }),
    };
    crate::receive::apply(pair.db(), &pair.client.account, content).unwrap();
    assert_eq!(
        briefs::view(pair.db(), voice_id(&pair, 1_000))
            .unwrap()
            .state,
        BriefState::None
    );
}

#[tokio::test]
async fn d023_a_visible_reply_to_their_own_voice_message_is_folded_in_and_another_stays_a_message()
{
    let pair = pair().await;
    known(&pair);
    pair.they_send(1_000, voice());
    let mut data = FlimData::new();
    data.brief = Some(brief_of(1_000, "Folded"));
    let reply = |at: u64, author: String, data: FlimData| {
        pair.they_send(
            at,
            with(
                data,
                DataMessage {
                    body: Some("Summary by Flim Messenger\n\nFolded".into()),
                    quote: Some(libsignal_service::proto::data_message::Quote {
                        id: Some(1_000),
                        author_aci: Some(author),
                        ..Default::default()
                    }),
                    ..DataMessage::default()
                },
            ),
        )
    };
    let outcome = reply(2_000, pair.sender_id().service_id_string(), data.clone());
    assert!(matches!(outcome, crate::receive::Outcome::Nothing));
    assert_eq!(
        briefs::view(pair.db(), voice_id(&pair, 1_000))
            .unwrap()
            .title,
        "Folded"
    );
    assert_eq!(
        messages::unread_in(pair.db(), &pair.chat().to_text()).unwrap(),
        1
    );
    // A reply that quotes someone else's message is an ordinary message.
    data.brief = Some(brief_of(5_000, "Nope"));
    let outcome = reply(3_000, "someone-else".into(), data);
    assert!(matches!(outcome, crate::receive::Outcome::NewMessage(_)));
    assert_eq!(
        briefs::view(pair.db(), voice_id(&pair, 1_000))
            .unwrap()
            .title,
        "Folded"
    );
}

#[tokio::test]
async fn d023_a_marked_voice_message_waits_for_the_senders_version_for_a_minute_and_none_coming_ends_it()
 {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let mut data = FlimData::new();
    data.brief_expected = true;
    pair.they_send(now - 5 * SECOND, with(data, voice()));
    let id = voice_id(&pair, now - 5 * SECOND);
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().state,
        BriefState::Expected
    );
    // New voice messages are listed after the marker was set; this one waits.
    briefs::candidates(pair.db(), now - 10 * SECOND, true).unwrap();
    assert!(briefs::candidates(pair.db(), now, true).unwrap().is_empty());
    // "No brief" ends the wait at once.
    let mut none = FlimData::new();
    none.no_brief = Some(NoBrief {
        target: now - 5 * SECOND,
    });
    pair.they_send(now - 4 * SECOND, with(none, DataMessage::default()));
    assert_eq!(briefs::candidates(pair.db(), now, true).unwrap(), [id]);
}

#[tokio::test]
async fn d023_a_marked_voice_message_whose_version_never_comes_is_made_here_after_the_minute() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let mut data = FlimData::new();
    data.brief_expected = true;
    pair.they_send(now - 5 * SECOND, with(data, voice()));
    let id = voice_id(&pair, now - 5 * SECOND);
    briefs::candidates(pair.db(), now - 10 * SECOND, true).unwrap();
    assert!(
        briefs::candidates(pair.db(), now + 10 * SECOND, true)
            .unwrap()
            .is_empty()
    );
    // The minute counts from the server's time, which the test gives as the same.
    assert_eq!(
        briefs::candidates(pair.db(), now + WITHIN_MS + 10 * SECOND, true).unwrap(),
        [id]
    );
}

#[tokio::test]
async fn d023_only_new_voice_messages_get_a_brief_by_themselves_and_older_ones_are_left_alone() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    // Already in Flim before the marker: left alone, also when a method is set up later.
    pair.they_send(now - 3 * 24 * 3600 * SECOND, voice());
    briefs::candidates(pair.db(), now - 100 * SECOND, false).unwrap();
    let old = pair
        .db()
        .run(|c| {
            c.execute(
                "UPDATE messages SET received_at = ?1",
                [(now - 200 * SECOND) as i64],
            )
        })
        .unwrap();
    assert_eq!(old, 1);
    // One that arrives after is listed, newest first, once.
    pair.they_send(now - 50 * SECOND, voice());
    pair.they_send(now - 40 * SECOND, voice());
    let ids = briefs::candidates(pair.db(), now, true).unwrap();
    assert_eq!(
        ids,
        [
            voice_id(&pair, now - 40 * SECOND),
            voice_id(&pair, now - 50 * SECOND)
        ]
    );
    // A stopped app goes on with the same ones, until each is made or has failed.
    assert_eq!(
        briefs::candidates(pair.db(), now + SECOND, true).unwrap(),
        ids
    );
    briefs::finish_on_device(pair.db(), ids[0], Ok(made())).unwrap();
    briefs::finish_on_device(pair.db(), ids[1], Err(BriefFailure::ServiceFault)).unwrap();
    assert!(
        briefs::candidates(pair.db(), now + SECOND, true)
            .unwrap()
            .is_empty()
    );
    // Lack of an answer is for the next time Flim is opened.
    briefs::finish_on_device(pair.db(), ids[1], Err(BriefFailure::NoAnswer)).unwrap();
    assert_eq!(
        briefs::candidates(pair.db(), now + SECOND, true).unwrap(),
        [ids[1]]
    );
}

fn made() -> Brief {
    Brief {
        title: "Plans".into(),
        summary: "See you.".into(),
        transcript: "x".into(),
    }
}

#[tokio::test]
async fn d023_what_came_before_a_method_was_set_up_is_left_alone_also_if_it_was_marked() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let mut data = FlimData::new();
    data.brief_expected = true;
    pair.they_send(now - 2 * WITHIN_MS, with(data, voice()));
    let id = voice_id(&pair, now - 2 * WITHIN_MS);
    // Nothing came within the minute, and there is nothing here to make one.
    assert_eq!(briefs::view(pair.db(), id).unwrap().state, BriefState::None);
    pair.they_send(now - 5 * SECOND, voice());
    briefs::set_method_in_use(pair.db(), true).unwrap();
    assert!(briefs::candidates(pair.db(), now, true).unwrap().is_empty());
}

#[tokio::test]
async fn d023_a_result_for_a_voice_message_deleted_meanwhile_is_thrown_away() {
    let pair = pair().await;
    known(&pair);
    pair.they_send(1_000, voice());
    let id = voice_id(&pair, 1_000);
    pair.delete(2_000, 1_000);
    briefs::finish_on_device(pair.db(), id, Ok(made())).unwrap();
    hidden_brief(&pair, 3_000, brief_of(1_000, "Too late"));
    let rows: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM briefs", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(rows, 0);
}

#[tokio::test]
async fn d023_a_recording_that_is_gone_is_a_failure_and_not_work_that_never_ends() {
    let pair = pair().await;
    known(&pair);
    let id = own_voice(&pair);
    let folder = pair.directory.path().join("files");
    std::fs::remove_dir_all(&folder).unwrap();
    let mut client = crate::client::Client::open(pair.db().clone()).unwrap();
    let late = messages::now() + 2 * WITHIN_MS;
    assert!(
        briefs::make(
            &mut client,
            &folder,
            id,
            &method("http://127.0.0.1:1"),
            late
        )
        .await
        .unwrap()
        .is_some()
    );
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().state,
        BriefState::Failed
    );
}

fn own_id(pair: &Pair, at: u64) -> i64 {
    let own = pair.own().service_id_string();
    messages::find(pair.db(), &pair.chat().to_text(), &own, at)
        .unwrap()
        .unwrap()
        .id
}

/// What another device of the user's sent to this chat.
fn sent_elsewhere(pair: &Pair, at: u64, message: DataMessage) {
    use libsignal_service::{
        content::{Content, ContentBody, SyncMessage, sync_message},
        proto::sync_message::Sent,
    };
    let content = Content {
        metadata: super::conversation::metadata(pair.own(), at),
        body: ContentBody::SynchronizeMessage(SyncMessage {
            content: Some(sync_message::Content::Sent(Sent {
                destination_service_id: Some(pair.sender_id().service_id_string()),
                timestamp: Some(at),
                message: Some(DataMessage {
                    timestamp: Some(at),
                    ..message
                }),
                ..Sent::default()
            })),
            ..SyncMessage::default()
        }),
    };
    crate::receive::apply(pair.db(), &pair.client.account, content).unwrap();
}

#[tokio::test]
async fn d023_a_voice_message_from_the_users_other_flim_is_treated_as_received() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    briefs::set_method_in_use(pair.db(), true).unwrap();
    briefs::candidates(pair.db(), now - SECOND, true).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    sent_elsewhere(&pair, now - 5 * SECOND, voice());
    let id = own_id(&pair, now - 5 * SECOND);
    // It may get a brief here, but nothing is asked or shared about it.
    assert_eq!(briefs::candidates(pair.db(), now, true).unwrap(), [id]);
    briefs::finish_on_device(pair.db(), id, Ok(made())).unwrap();
    assert!(briefs::question(pair.db(), id, now).unwrap().is_none());
    // One the other Flim made is attached, and its visible reply is folded in.
    sent_elsewhere(&pair, now - 4 * SECOND, voice());
    let mut data = FlimData::new();
    data.brief = Some(brief_of(now - 4 * SECOND, "From my tablet"));
    sent_elsewhere(
        &pair,
        now - 3 * SECOND,
        with(
            data,
            DataMessage {
                body: Some("Summary".into()),
                quote: Some(libsignal_service::proto::data_message::Quote {
                    id: Some(now - 4 * SECOND),
                    author_aci: Some(pair.own().service_id_string()),
                    ..Default::default()
                }),
                ..DataMessage::default()
            },
        ),
    );
    let id = own_id(&pair, now - 4 * SECOND);
    assert_eq!(briefs::view(pair.db(), id).unwrap().title, "From my tablet");
    assert_eq!(messages::recent(pair.db(), 10).unwrap().len(), 2);
}

#[tokio::test]
async fn d023_a_voice_message_over_a_month_old_or_in_a_request_gets_nothing_by_itself() {
    let pair = pair().await;
    let now = messages::now();
    briefs::candidates(pair.db(), now - SECOND, true).unwrap();
    // Not accepted: no brief until it is.
    pair.they_send(now - 10 * SECOND, voice());
    assert!(briefs::candidates(pair.db(), now, true).unwrap().is_empty());
    known(&pair);
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE messages SET received_at = ?1",
                [(now + SECOND) as i64],
            )
        })
        .unwrap();
    assert_eq!(
        briefs::candidates(pair.db(), now + 2 * SECOND, true)
            .unwrap()
            .len(),
        1
    );
    // A voice message sent more than a month ago, only now fetched.
    let long_ago = now - 31 * 24 * 3600 * SECOND;
    pair.they_send(long_ago, voice());
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE messages SET received_at = ?1",
                [(now + 5 * SECOND) as i64],
            )
        })
        .unwrap();
    let listed = briefs::candidates(pair.db(), now + 6 * SECOND, true).unwrap();
    assert!(!listed.contains(&voice_id(&pair, long_ago)));
}

#[tokio::test]
async fn d023_the_context_is_the_reply_target_and_five_messages_before_as_text() {
    let pair = pair().await;
    known(&pair);
    for (at, body) in [
        (1_000, "one"),
        (2_000, "two"),
        (3_000, "three"),
        (4_000, "four"),
        (5_000, "five"),
        (6_000, "six"),
    ] {
        pair.they_send(
            at,
            DataMessage {
                body: Some(body.into()),
                ..DataMessage::default()
            },
        );
    }
    pair.they_send(
        7_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            body: Some("my cat".into()),
            ..DataMessage::default()
        },
    );
    pair.they_send(
        8_000,
        DataMessage {
            attachments: vec![pointer("audio/aac", 1)],
            quote: Some(libsignal_service::proto::data_message::Quote {
                id: Some(1_000),
                author_aci: Some(pair.sender_id().service_id_string()),
                text: Some("one".into()),
                ..Default::default()
            }),
            ..DataMessage::default()
        },
    );
    let id = voice_id(&pair, 8_000);
    let items = briefs::context(pair.db(), id).unwrap();
    let texts: Vec<_> = items
        .iter()
        .map(|i| (i.reply_target, i.text.as_str()))
        .collect();
    assert_eq!(
        texts,
        [
            (true, "one"),
            (false, "three"),
            (false, "four"),
            (false, "five"),
            (false, "six"),
            (false, "Photo: my cat")
        ]
    );
    // Media itself is never included, only its kind.
    assert!(items.iter().all(|item| item.text.len() < 60));
}

#[tokio::test]
async fn d023_the_visible_reply_is_cut_and_says_who_made_it_and_is_left_out_when_empty() {
    assert_eq!(
        briefs::visible_text("Yhteenveto", "Plans", "See you."),
        Some("Yhteenveto\n\nPlans\n\nSee you.".into())
    );
    assert_eq!(
        briefs::visible_text("Yhteenveto", "", "Only this"),
        Some("Yhteenveto\n\nOnly this".into())
    );
    assert_eq!(briefs::visible_text("Yhteenveto", "", ""), None);
    let long = briefs::visible_text("Yhteenveto", &"a".repeat(60), &"b".repeat(300)).unwrap();
    assert_eq!(long.lines().nth(2).unwrap().chars().count(), 40);
    assert_eq!(long.lines().nth(4).unwrap().chars().count(), 170);
}

#[test]
fn d021_a_long_transcript_is_shortened_from_the_end_to_fit_the_field() {
    let long = BriefData {
        target: 1,
        title: "t".into(),
        summary: "s".into(),
        transcript: "ö".repeat(30_000),
    };
    let fitted = long.clone().fitted();
    let mut data = FlimData::new();
    data.brief = Some(fitted.clone());
    assert!(data.encode_to_vec().len() <= crate::flim_data::MAX_SIZE);
    assert!(fitted.transcript.ends_with('…'));
    assert!(
        long.transcript
            .starts_with(fitted.transcript.trim_end_matches('…'))
    );
    let short = BriefData {
        transcript: "short".into(),
        ..long
    };
    assert_eq!(short.clone().fitted(), short);
}

/// An OpenAI-compatible server that answers the two requests.
async fn fake_service(status: u16) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut chunk = [0_u8; 8192];
                loop {
                    let n = stream.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&chunk[..n]);
                    if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&data[..at]).to_lowercase();
                        let length = head
                            .lines()
                            .find_map(|l| {
                                l.strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        if data.len() >= at + 4 + length {
                            let transcribing = head.contains("audio/transcriptions");
                            let body = if status != 200 {
                                String::new()
                            } else if transcribing {
                                r#"{"text":"See you at six."}"#.to_owned()
                            } else {
                                r#"{"choices":[{"message":{"content":"{\"title\":\"Plans\",\"summary\":\"See you at six.\"}"}}]}"#.to_owned()
                            };
                            let reply = format!(
                                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            let _ = stream.write_all(reply.as_bytes()).await;
                            return;
                        }
                    }
                }
            });
        }
    });
    address
}

fn method(address: &str) -> BriefMethod {
    BriefMethod::Custom {
        transcription_address: address.into(),
        transcription_key: "k1".into(),
        transcription_model: "m1".into(),
        summary_address: address.into(),
        summary_key: "k2".into(),
        summary_model: "m2".into(),
    }
}

/// The user's own voice message, written and kept with its file.
fn own_voice(pair: &Pair) -> i64 {
    let mut audio: send::OutgoingFile = file(pair, "voice.m4a", "audio/mp4", b"sound");
    audio.voice_message = true;
    let folder = pair.directory.path().join("files");
    let message = send::write_media(
        &pair.client,
        &pair.chat(),
        "",
        None,
        media_of(&[audio], &folder, false),
    )
    .unwrap();
    message.id
}

#[tokio::test]
async fn d023_a_brief_is_made_with_the_method_and_stays_on_the_phone_if_the_minute_has_passed() {
    let pair = pair().await;
    known(&pair);
    let id = own_voice(&pair);
    let message = messages::get(pair.db(), id).unwrap().unwrap();
    let address = fake_service(200).await;
    let mut client = crate::client::Client::open(pair.db().clone()).unwrap();
    let late = message.sent_at + 10 * 60 * SECOND;
    let folder = pair.directory.path().join("files");
    assert_eq!(
        briefs::make(&mut client, &folder, id, &method(&address), late)
            .await
            .unwrap(),
        None
    );
    let view = briefs::view(pair.db(), id).unwrap();
    assert_eq!(
        (view.state, view.title.as_str(), view.made_here),
        (BriefState::Ready, "Plans", true)
    );
    assert_eq!(view.transcript, "See you at six.");
    // Not shared by itself so late, but "Share summary" is offered.
    assert!(view.can_share_visible);
}

#[tokio::test]
async fn d023_a_failure_is_shown_with_its_reason_and_a_later_try_can_make_it() {
    let pair = pair().await;
    known(&pair);
    let id = own_voice(&pair);
    let message = messages::get(pair.db(), id).unwrap().unwrap();
    let late = message.sent_at + 10 * 60 * SECOND;
    let folder = pair.directory.path().join("files");
    let mut client = crate::client::Client::open(pair.db().clone()).unwrap();
    let refused = fake_service(401).await;
    let failure = briefs::make(&mut client, &folder, id, &method(&refused), late)
        .await
        .unwrap();
    assert_eq!(failure, Some(BriefFailure::SignInRefused));
    let view = briefs::view(pair.db(), id).unwrap();
    assert_eq!(
        (view.state, view.failure),
        (BriefState::Failed, Some(BriefFailure::SignInRefused))
    );
    let good = fake_service(200).await;
    assert_eq!(
        briefs::make(&mut client, &folder, id, &method(&good), late)
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().state,
        BriefState::Ready
    );
    // A result that is ready is kept, and asking again changes nothing.
    assert_eq!(
        briefs::make(&mut client, &folder, id, &method(&refused), late)
            .await
            .unwrap(),
        None
    );
    assert_eq!(briefs::view(pair.db(), id).unwrap().title, "Plans");
}

#[tokio::test]
async fn d023_a_method_on_the_phone_gives_its_result_through_the_core() {
    let pair = pair().await;
    known(&pair);
    let id = own_voice(&pair);
    let mut client = crate::client::Client::open(pair.db().clone()).unwrap();
    let folder = pair.directory.path().join("files");
    let (path, context) = briefs::start_on_device(&mut client, &folder, id, messages::now())
        .await
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"sound");
    assert!(context.is_empty());
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().state,
        BriefState::Working
    );
    briefs::finish_on_device(pair.db(), id, Err(BriefFailure::General)).unwrap();
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().failure,
        Some(BriefFailure::General)
    );
    briefs::finish_on_device(
        pair.db(),
        id,
        Ok(Brief {
            title: "T".into(),
            summary: "S".into(),
            transcript: "X".into(),
        }),
    )
    .unwrap();
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().state,
        BriefState::Ready
    );
}

#[tokio::test]
async fn d023_the_question_comes_with_a_ready_summary_only_while_the_setting_is_ask_and_someone_lacks_flim()
 {
    let pair = pair().await;
    known(&pair);
    let id = own_voice(&pair);
    let message = messages::get(pair.db(), id).unwrap().unwrap();
    briefs::finish_on_device(
        pair.db(),
        id,
        Ok(Brief {
            title: "Plans".into(),
            summary: "See you.".into(),
            transcript: "x".into(),
        }),
    )
    .unwrap();
    let soon = message.sent_at + 20 * SECOND;
    let asked = briefs::question(pair.db(), id, soon).unwrap().unwrap();
    assert_eq!(
        (asked.title.as_str(), asked.summary.as_str()),
        ("Plans", "See you.")
    );
    // Not after the minute.
    assert!(
        briefs::question(pair.db(), id, message.sent_at + WITHIN_MS + SECOND)
            .unwrap()
            .is_none()
    );
    // Not if the person is known to use Flim.
    messages::saw_flim_user(pair.db(), &pair.sender_id(), messages::now()).unwrap();
    assert!(briefs::question(pair.db(), id, soon).unwrap().is_none());
    // Not once the user has chosen.
    let pair2 = pair;
    let mut mine = settings::get(pair2.db()).unwrap();
    mine.send_summaries = SummaryChoice::On;
    settings::set(pair2.db(), &mine).unwrap();
    assert!(briefs::question(pair2.db(), id, soon).unwrap().is_none());
}

#[tokio::test]
async fn d023_deleting_a_voice_message_for_everyone_or_its_expiry_removes_its_brief() {
    let pair = pair().await;
    known(&pair);
    pair.they_send(1_000, voice());
    hidden_brief(&pair, 2_000, brief_of(1_000, "Gone soon"));
    let id = voice_id(&pair, 1_000);
    assert_eq!(
        briefs::view(pair.db(), id).unwrap().state,
        BriefState::Ready
    );
    pair.delete(3_000, 1_000);
    assert_eq!(briefs::view(pair.db(), id).unwrap().state, BriefState::None);
    // And one that is removed outright.
    pair.they_send(4_000, voice());
    hidden_brief(&pair, 5_000, brief_of(4_000, "Also gone"));
    let id = voice_id(&pair, 4_000);
    pair.db()
        .run(|c| c.execute("DELETE FROM messages WHERE id = ?1", [id]))
        .unwrap();
    let left: i64 = pair
        .db()
        .run(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM briefs WHERE sent_at = 4000",
                [],
                |r| r.get(0),
            )
        })
        .unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn d020_a_notification_for_a_voice_message_waits_for_its_title_for_20_seconds() {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let mut data = FlimData::new();
    data.brief_expected = true;
    pair.they_send(now - 3 * SECOND, with(data, voice()));
    // Other messages are not held up.
    pair.they_send(
        now - 2 * SECOND,
        DataMessage {
            body: Some("text".into()),
            ..DataMessage::default()
        },
    );
    let due = notify::due(pair.db(), now, None).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].body.as_deref(), Some("text"));
    // The title comes within the wait: notified once, with it, and no text.
    hidden_brief(&pair, now - SECOND, brief_of(now - 3 * SECOND, "Plans"));
    let due = notify::due(pair.db(), now + SECOND, None).unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(
        (
            due[0].kind,
            due[0].voice,
            due[0].title.as_deref(),
            due[0].body.clone()
        ),
        (NoticeKind::Message, true, Some("Plans"), None)
    );
    assert!(
        notify::due(pair.db(), now + 2 * SECOND, None)
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn d020_a_voice_message_whose_title_does_not_come_is_notified_as_an_ordinary_one_after_20_seconds()
 {
    let pair = pair().await;
    known(&pair);
    let now = messages::now();
    let mut data = FlimData::new();
    data.brief_expected = true;
    pair.they_send(now - 3 * SECOND, with(data, voice()));
    assert!(
        notify::due(pair.db(), now + 10 * SECOND, None)
            .unwrap()
            .is_empty()
    );
    let due = notify::due(pair.db(), now + 25 * SECOND, None).unwrap();
    assert_eq!(
        (due.len(), due[0].voice, due[0].title.clone()),
        (1, true, None)
    );
    // One that is not marked rings at once.
    pair.they_send(now + 30 * SECOND, voice());
    let due = notify::due(pair.db(), now + 30 * SECOND, None).unwrap();
    assert_eq!(due.len(), 1);
}

#[tokio::test]
async fn d024_the_check_makes_a_brief_of_the_sample_and_says_why_if_it_cannot() {
    let pair = pair().await;
    let sample = pair.directory.path().join("sample.m4a");
    std::fs::write(&sample, b"sound").unwrap();
    let path = sample.to_string_lossy().into_owned();
    let good = fake_service(200).await;
    assert!(matches!(
        briefs::check_method(&path, "audio/mp4", &method(&good))
            .await
            .unwrap(),
        briefs::MethodCheck::Worked { ref title, ref summary } if !title.is_empty() && !summary.is_empty()
    ));
    let refused = fake_service(401).await;
    assert_eq!(
        briefs::check_method(&path, "audio/mp4", &method(&refused))
            .await
            .unwrap(),
        briefs::MethodCheck::Failed {
            failure: BriefFailure::SignInRefused
        }
    );
    // Nothing is kept by a check.
    let rows: i64 = pair
        .db()
        .run(|c| c.query_row("SELECT COUNT(*) FROM briefs", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(rows, 0);
}
