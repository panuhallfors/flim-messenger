// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Photos, videos, files and voice messages (decisions 016 and 017).

use libsignal_service::{
    content::DataMessage,
    proto::{AttachmentPointer, data_message},
};

use super::{Pair, pair};
use crate::{
    Error,
    attachments::{self, AttachmentState, SharedKind},
    media,
    messages::{self, MessageKind},
    receive::Outcome,
    send::{self, Media, OutgoingFile},
};

fn exif(orientation: u16, with_gps: bool) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend(b"II*\0\x08\0\0\0");
    let entries: u16 = if with_gps { 2 } else { 1 };
    tiff.extend(entries.to_le_bytes());
    tiff.extend(0x0112_u16.to_le_bytes());
    tiff.extend(3_u16.to_le_bytes());
    tiff.extend(1_u32.to_le_bytes());
    tiff.extend(orientation.to_le_bytes());
    tiff.extend([0, 0]);
    if with_gps {
        // A GPS pointer, and then some "GPS" data after the table.
        tiff.extend(0x8825_u16.to_le_bytes());
        tiff.extend(4_u16.to_le_bytes());
        tiff.extend(1_u32.to_le_bytes());
        tiff.extend(100_u32.to_le_bytes());
    }
    tiff.extend(0_u32.to_le_bytes());
    tiff.extend(b"GPSLatitude 60.1699 N GPSLongitude 24.9384 E");
    let mut segment = vec![0xFF, 0xE1];
    segment.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    segment.extend(b"Exif\0\0");
    segment.extend(tiff);
    segment
}

fn jpeg(orientation: Option<u16>, extra: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8];
    bytes.extend([0xFF, 0xE0, 0, 16]);
    bytes.extend(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    if let Some(orientation) = orientation {
        bytes.extend(exif(orientation, true));
    }
    // A comment and a camera-maker block.
    bytes.extend([0xFF, 0xFE, 0, 13]);
    bytes.extend(b"taken at ho");
    bytes.extend([0xFF, 0xED, 0, 10]);
    bytes.extend(b"Photoshp");
    bytes.extend(extra);
    // A table, the frame, and the scan with its data.
    bytes.extend([0xFF, 0xDB, 0, 4, 1, 2]);
    bytes.extend([0xFF, 0xC0, 0, 8, 8, 0, 1, 0, 1, 1]);
    bytes.extend([0xFF, 0xDA, 0, 4, 1, 2, 0xAB, 0xCD, 0xEF, 0xFF, 0xD9]);
    bytes
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn d016_a_photo_loses_where_it_was_taken_and_keeps_which_way_up_it_is() {
    let original = jpeg(Some(6), b"");
    assert!(contains(&original, b"GPSLatitude"));
    let clean = media::strip_metadata("image/jpeg", &original).unwrap();
    for gone in [&b"GPSLatitude"[..], b"taken at", b"Photoshp", b"GPS"] {
        assert!(!contains(&clean, gone), "{gone:?}");
    }
    // The picture itself is untouched, and it is still turned the right way.
    assert!(contains(
        &clean,
        &[0xFF, 0xDA, 0, 4, 1, 2, 0xAB, 0xCD, 0xEF, 0xFF, 0xD9]
    ));
    assert!(contains(&clean, b"JFIF"));
    assert_eq!(media::strip_metadata("image/jpeg", &clean).unwrap(), clean);
    assert_eq!(crate::tests::media_orientation(&clean), Some(6));
    // Upright pictures need no orientation at all.
    let upright = media::strip_metadata("image/jpeg", &jpeg(Some(1), b"")).unwrap();
    assert_eq!(crate::tests::media_orientation(&upright), None);
    assert!(!contains(&upright, b"Exif"));
    assert!(media::strip_metadata("image/jpeg", b"not a picture").is_err());
    assert!(media::strip_metadata("image/jpeg", &original[..30]).is_err());
}

#[test]
fn d016_details_after_the_start_of_the_picture_go_too() {
    let secret = exif(6, true);
    let mut photo = jpeg(None, &[]);
    let clean = media::strip_metadata("image/jpeg", &photo).unwrap();
    // Between two parts of the picture, and in a second one after the end.
    let end = photo.len() - 2;
    assert_eq!(&photo[end..], [0xFF, 0xD9]);
    photo.splice(end..end, secret);
    photo.extend(jpeg(Some(6), b"somewhere"));
    let stripped = media::strip_metadata("image/jpeg", &photo).unwrap();
    assert!(!contains(&stripped, b"somewhere"));
    // Only the way up is kept of the details.
    assert_eq!(stripped.len() - clean.len(), 36);
}

#[test]
fn d016_text_and_time_in_other_picture_formats_go_too() {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let chunk = |kind: &[u8; 4], data: &[u8]| {
        let mut out = (data.len() as u32).to_be_bytes().to_vec();
        out.extend(kind);
        out.extend(data);
        out.extend([0, 0, 0, 0]);
        out
    };
    png.extend(chunk(b"IHDR", &[0; 13]));
    png.extend(chunk(b"tEXt", b"GPS 60.1 24.9"));
    png.extend(chunk(b"eXIf", b"GPSLatitude"));
    png.extend(chunk(b"tIME", &[0; 7]));
    png.extend(chunk(b"IDAT", b"pixels"));
    png.extend(chunk(b"IEND", b""));
    let clean = media::strip_metadata("image/png", &png).unwrap();
    assert!(!contains(&clean, b"GPS") && !contains(&clean, b"tIME"));
    assert!(contains(&clean, b"IHDR") && contains(&clean, b"pixels") && contains(&clean, b"IEND"));

    let mut body = b"WEBP".to_vec();
    let riff = |kind: &[u8; 4], data: &[u8]| {
        let mut out = kind.to_vec();
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        if data.len() % 2 == 1 {
            out.push(0);
        }
        out
    };
    body.extend(riff(
        b"VP8X",
        &[0x08 | 0x04 | 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ));
    body.extend(riff(b"EXIF", b"GPSLatitude"));
    body.extend(riff(b"VP8 ", b"pixels"));
    body.extend(riff(b"XMP ", b"location"));
    let mut webp = b"RIFF".to_vec();
    webp.extend((body.len() as u32).to_le_bytes());
    webp.extend(body);
    let clean = media::strip_metadata("image/webp", &webp).unwrap();
    assert!(!contains(&clean, b"GPS") && !contains(&clean, b"location"));
    assert!(contains(&clean, b"pixels"));
    assert_eq!(
        clean[20] & 0x0C,
        0,
        "the flags for EXIF and XMP are cleared"
    );
    assert_eq!(
        u32::from_le_bytes(clean[4..8].try_into().unwrap()) as usize,
        clean.len() - 8
    );
    // A format that cannot be made clean here is refused.
    assert!(media::strip_metadata("image/heic", b"x").is_err());
    assert!(media::strip_metadata("video/mp4", b"x").is_err());
}

pub(super) fn pointer(content_type: &str, flags: u32) -> AttachmentPointer {
    AttachmentPointer {
        content_type: Some(content_type.into()),
        file_name: Some("a.bin".into()),
        size: Some(1234),
        flags: Some(flags),
        key: Some(vec![1; 64]),
        width: Some(40),
        height: Some(30),
        ..Default::default()
    }
}

#[tokio::test]
async fn d016_files_that_arrive_are_listed_and_wait_to_be_fetched() {
    let pair = pair().await;
    let outcome = pair.they_send(
        1_000,
        DataMessage {
            body: Some("my holiday".into()),
            attachments: vec![pointer("image/jpeg", 0), pointer("video/mp4", 0)],
            ..DataMessage::default()
        },
    );
    let Outcome::NewMessage(message) = outcome else {
        panic!("not a message")
    };
    assert_eq!(message.kind, MessageKind::Text);
    assert_eq!(message.body, "my holiday");
    assert_eq!(message.attachments.len(), 2);
    let first = &message.attachments[0];
    assert_eq!(
        (first.content_type.as_str(), first.size, first.width),
        ("image/jpeg", 1234, Some(40))
    );
    assert_eq!(first.state, AttachmentState::Waiting);
    assert!(!first.voice_message);
    // Without a caption it is still a message, and a sticker is a picture.
    let bare = pair.they_send(
        2_000,
        DataMessage {
            attachments: vec![pointer("image/png", 0)],
            ..DataMessage::default()
        },
    );
    assert!(
        matches!(bare, Outcome::NewMessage(ref m) if m.body.is_empty() && m.attachments.len() == 1)
    );
    let sticker = pair.they_send(
        3_000,
        DataMessage {
            sticker: Some(data_message::Sticker {
                data: Some(pointer("image/webp", 0)),
                ..Default::default()
            }),
            ..DataMessage::default()
        },
    );
    assert!(
        matches!(sticker, Outcome::NewMessage(ref m) if m.attachments[0].content_type == "image/webp")
    );
}

#[tokio::test]
async fn d017_a_voice_message_from_another_app_is_a_voice_message() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("audio/aac", 1)],
            ..DataMessage::default()
        },
    );
    let voice = &pair.stored(1_000).attachments[0];
    assert!(voice.voice_message && !voice.played);
}

#[test]
fn d016_what_is_fetched_by_itself_depends_on_the_network() {
    let mib = 1024 * 1024;
    assert!(attachments::fetched_by_itself("video/mp4", 30 * mib, true));
    assert!(attachments::fetched_by_itself("application/pdf", mib, true));
    assert!(attachments::fetched_by_itself("image/jpeg", 2 * mib, false));
    assert!(!attachments::fetched_by_itself(
        "image/jpeg",
        30 * mib,
        false
    ));
    assert!(!attachments::fetched_by_itself("video/mp4", mib, false));
    assert!(!attachments::fetched_by_itself(
        "video/mp4",
        200 * mib,
        true
    ));
}

pub(super) fn file(pair: &Pair, name: &str, content_type: &str, bytes: &[u8]) -> OutgoingFile {
    let path = pair.directory.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    OutgoingFile {
        path: path.to_string_lossy().into_owned(),
        content_type: content_type.into(),
        file_name: Some(name.into()),
        voice_message: false,
        width: Some(1),
        height: Some(1),
    }
}

pub(super) fn media_of<'a>(
    files: &'a [OutgoingFile],
    folder: &'a std::path::Path,
    view_once: bool,
) -> Media<'a> {
    Media {
        files,
        folder,
        view_once,
    }
}

#[tokio::test]
async fn d016_a_photo_is_made_clean_before_it_is_kept_for_sending() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let photo = file(&pair, "a.jpg", "image/jpeg", &jpeg(Some(3), b""));
    let message = send::write_media(
        &pair.client,
        &pair.chat(),
        "caption",
        None,
        media_of(&[photo], &folder, false),
    )
    .unwrap();
    assert_eq!(
        (message.body.as_str(), message.state),
        ("caption", messages::MessageState::Sending)
    );
    let attachment = &message.attachments[0];
    assert_eq!(attachment.state, AttachmentState::Present);
    let kept = attachments::contents(pair.db(), &folder, attachment.id)
        .unwrap()
        .unwrap();
    assert!(!contains(&kept, b"GPSLatitude"));
    // Waiting for upload: a file that is on the phone and has no pointer.
    assert_eq!(
        attachments::to_upload(pair.db(), message.id).unwrap().len(),
        1
    );
    assert!(
        attachments::pointers_of(pair.db(), message.id)
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn d016_what_cannot_be_made_clean_is_refused_and_nothing_is_kept() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let heic = file(&pair, "a.heic", "image/heic", b"heic");
    let result = send::write_media(
        &pair.client,
        &pair.chat(),
        "",
        None,
        media_of(&[heic], &folder, false),
    );
    assert!(matches!(result, Err(Error::Invalid(_))));
    assert!(messages::recent(pair.db(), 10).unwrap().is_empty());
    assert!(!folder.exists() || std::fs::read_dir(&folder).unwrap().next().is_none());
    // Too many, none, and a missing file.
    assert!(
        send::write_media(
            &pair.client,
            &pair.chat(),
            "",
            None,
            media_of(&[], &folder, false)
        )
        .is_err()
    );
    let missing = OutgoingFile {
        path: "/nonexistent/file".into(),
        ..file(&pair, "b.txt", "text/plain", b"x")
    };
    assert!(
        send::write_media(
            &pair.client,
            &pair.chat(),
            "",
            None,
            media_of(&[missing], &folder, false)
        )
        .is_err()
    );
}

#[tokio::test]
async fn d016_view_once_is_for_one_photo_or_video_and_a_voice_message_for_one_recording() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let a = file(&pair, "a.jpg", "image/jpeg", &jpeg(None, b""));
    let b = file(&pair, "b.jpg", "image/jpeg", &jpeg(None, b""));
    let doc = file(&pair, "c.pdf", "application/pdf", b"%PDF");
    let two = [a.clone(), b];
    assert!(
        send::write_media(
            &pair.client,
            &pair.chat(),
            "",
            None,
            media_of(&two, &folder, true)
        )
        .is_err()
    );
    assert!(
        send::write_media(
            &pair.client,
            &pair.chat(),
            "",
            None,
            media_of(&[doc], &folder, true)
        )
        .is_err()
    );
    assert!(
        send::write_media(
            &pair.client,
            &pair.chat(),
            "",
            None,
            media_of(&[a], &folder, true)
        )
        .is_ok()
    );
    let mut audio = file(&pair, "d.m4a", "audio/mp4", b"voice");
    audio.voice_message = true;
    let voice = send::write_media(
        &pair.client,
        &pair.chat(),
        "",
        None,
        media_of(&[audio.clone()], &folder, false),
    )
    .unwrap();
    assert!(voice.attachments[0].voice_message);
    let mut photo = file(&pair, "e.jpg", "image/jpeg", &jpeg(None, b""));
    photo.voice_message = true;
    assert!(
        send::write_media(
            &pair.client,
            &pair.chat(),
            "",
            None,
            media_of(&[photo], &folder, false)
        )
        .is_err()
    );
}

#[tokio::test]
async fn d016_the_files_of_a_message_that_is_gone_are_removed_from_the_phone() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let photo = file(&pair, "a.jpg", "image/jpeg", &jpeg(None, b""));
    let message = send::write_media(
        &pair.client,
        &pair.chat(),
        "",
        None,
        media_of(&[photo], &folder, false),
    )
    .unwrap();
    let count = || std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(count(), 1);
    assert_eq!(attachments::sweep(pair.db(), &folder).unwrap(), 0);
    // It expires.
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE messages SET expires_in = 1, expire_start = 1 WHERE id = ?1",
                [message.id],
            )
        })
        .unwrap();
    messages::expire(pair.db(), 100_000).unwrap();
    assert_eq!(attachments::sweep(pair.db(), &folder).unwrap(), 1);
    assert_eq!(count(), 0);
    // So does a file nothing ever held, left by an interrupted run.
    attachments::keep(&folder, &attachments::seal(b"orphan".to_vec())).unwrap();
    assert_eq!(attachments::sweep(pair.db(), &folder).unwrap(), 1);
}

#[tokio::test]
async fn d016_nothing_is_fetched_for_a_request_that_was_not_accepted() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            ..DataMessage::default()
        },
    );
    let id = pair.stored(1_000).attachments[0].id;
    let mut client = crate::client::Client::open(pair.db().clone()).unwrap();
    let folder = pair.directory.path().join("files");
    assert!(matches!(
        attachments::fetch(&mut client, &folder, id).await,
        Err(Error::NotAllowed)
    ));
    assert_eq!(
        attachments::fetch_automatically(&mut client, &folder, true)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn d016_a_view_once_photo_can_be_opened_once_and_is_then_gone_everywhere() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            is_view_once: Some(true),
            ..DataMessage::default()
        },
    );
    let message = pair.stored(1_000);
    assert!(message.view_once);
    // Present on the phone, as if fetched.
    let sealed = attachments::seal(b"photo".to_vec());
    let name = attachments::keep(&folder, &sealed).unwrap();
    pair.db()
        .run(|c| {
            c.execute(
                "UPDATE attachments SET state = 1, path = ?1, key = ?2, pointer = NULL",
                rusqlite::params![name, sealed.key],
            )
        })
        .unwrap();

    assert_eq!(
        attachments::open_view_once(pair.db(), message.id)
            .unwrap()
            .len(),
        1
    );
    // Not a second time.
    assert!(matches!(
        attachments::open_view_once(pair.db(), message.id),
        Err(Error::NotAllowed)
    ));
    let copy = attachments::open_copy(pair.db(), &folder, message.attachments[0].id)
        .unwrap()
        .unwrap();
    let told = attachments::finish_view_once(pair.db(), &folder, message.id).unwrap();
    assert!(!copy.exists());
    assert_eq!(told, Some((pair.sender_id().service_id_string(), 1_000)));
    let gone = pair.stored(1_000);
    assert!(gone.deleted && gone.attachments.is_empty() && !gone.view_once);
    attachments::close_all_copies(&folder).unwrap();
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    assert!(attachments::open_view_once(pair.db(), message.id).is_err());
}

#[tokio::test]
async fn d016_a_view_once_message_left_open_by_a_stopped_app_is_never_seen_twice() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            is_view_once: Some(true),
            ..DataMessage::default()
        },
    );
    let id = pair.stored(1_000).id;
    attachments::open_view_once(pair.db(), id).unwrap();
    attachments::finish_interrupted(pair.db(), &folder).unwrap();
    assert!(pair.stored(1_000).deleted);
}

#[tokio::test]
async fn d016_a_view_once_message_opened_on_another_device_goes_here_too() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            is_view_once: Some(true),
            ..DataMessage::default()
        },
    );
    attachments::opened_elsewhere(pair.db(), &pair.sender_id().service_id_string(), 1_000).unwrap();
    let gone = pair.stored(1_000);
    assert!(gone.deleted && gone.attachments.is_empty());
}

#[tokio::test]
async fn d017_a_voice_message_is_played_once_and_the_other_devices_know() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("audio/aac", 1)],
            ..DataMessage::default()
        },
    );
    let id = pair.stored(1_000).attachments[0].id;
    assert_eq!(
        attachments::mark_played(pair.db(), id).unwrap(),
        Some((pair.sender_id().service_id_string(), 1_000))
    );
    assert!(pair.stored(1_000).attachments[0].played);
    // Playing it again tells nobody anything.
    assert_eq!(attachments::mark_played(pair.db(), id).unwrap(), None);
    // Played on another device.
    pair.they_send(
        2_000,
        DataMessage {
            attachments: vec![pointer("audio/aac", 1)],
            ..DataMessage::default()
        },
    );
    attachments::played_elsewhere(pair.db(), &pair.sender_id().service_id_string(), 2_000).unwrap();
    assert!(pair.stored(2_000).attachments[0].played);
}

#[tokio::test]
async fn d016_everything_shared_in_a_chat_is_found_by_kind_without_view_once_and_voice() {
    let pair = pair().await;
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            ..DataMessage::default()
        },
    );
    pair.they_send(
        2_000,
        DataMessage {
            attachments: vec![pointer("video/mp4", 0)],
            ..DataMessage::default()
        },
    );
    pair.they_send(
        3_000,
        DataMessage {
            attachments: vec![pointer("application/pdf", 0)],
            ..DataMessage::default()
        },
    );
    pair.they_send(
        4_000,
        DataMessage {
            attachments: vec![pointer("audio/aac", 1)],
            ..DataMessage::default()
        },
    );
    pair.they_send(
        5_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            is_view_once: Some(true),
            ..DataMessage::default()
        },
    );
    pair.they_send(
        6_000,
        DataMessage {
            body: Some("see https://example.com".into()),
            preview: vec![libsignal_service::proto::Preview {
                url: Some("https://example.com".into()),
                title: Some("Example".into()),
                ..Default::default()
            }],
            ..DataMessage::default()
        },
    );
    let times = |kind| -> Vec<u64> {
        attachments::shared(pair.db(), &pair.chat(), kind, 10)
            .unwrap()
            .into_iter()
            .map(|message| message.sent_at)
            .collect()
    };
    assert_eq!(times(SharedKind::Media), [2_000, 1_000]);
    assert_eq!(times(SharedKind::Files), [3_000]);
    assert_eq!(times(SharedKind::Links), [6_000]);
}

/// Everything in a folder and the folders in it.
fn all_files(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            found.extend(all_files(&entry.path()));
        } else {
            found.push(entry.path());
        }
    }
    found
}

/// A document sent from here, under a name.
fn own_document(pair: &Pair, name: &str) -> i64 {
    let mut document = file(pair, "source", "text/plain", b"a secret plan");
    document.file_name = Some(name.into());
    let folder = pair.directory.path().join("files");
    let files = [document];
    let media = media_of(&files, &folder, false);
    send::write_media(&pair.client, &pair.chat(), "", None, media)
        .unwrap()
        .attachments[0]
        .id
}

#[tokio::test]
async fn d016_a_copy_opened_for_viewing_ends_in_what_the_file_is_when_it_was_sent_without_a_name() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let mut unnamed = file(&pair, "source", "text/plain", b"hello");
    unnamed.file_name = None;
    let files = [unnamed];
    let media = media_of(&files, &folder, false);
    let id = send::write_media(&pair.client, &pair.chat(), "", None, media)
        .unwrap()
        .attachments[0]
        .id;
    let copy = attachments::open_copy(pair.db(), &folder, id)
        .unwrap()
        .unwrap();
    assert_eq!(copy.file_name().unwrap(), "file.txt");
    // A name that was sent is kept, and one that leads elsewhere is not used.
    let named = attachments::open_copy(pair.db(), &folder, own_document(&pair, "../a.txt"))
        .unwrap()
        .unwrap();
    assert_eq!(named.file_name().unwrap(), "a.txt");
}

#[tokio::test]
async fn d009_each_file_is_kept_encrypted_with_a_key_of_its_own() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let (one, two) = (own_document(&pair, "a.txt"), own_document(&pair, "a.txt"));
    let kept = all_files(&folder);
    assert_eq!(kept.len(), 2);
    for path in &kept {
        assert!(!contains(&std::fs::read(path).unwrap(), b"secret"));
    }
    let keys: i64 = pair
        .db()
        .run(|c| {
            c.query_row("SELECT COUNT(DISTINCT key) FROM attachments", [], |r| {
                r.get(0)
            })
        })
        .unwrap();
    assert_eq!(keys, 2);
    for id in [one, two] {
        assert_eq!(
            attachments::contents(pair.db(), &folder, id)
                .unwrap()
                .unwrap(),
            b"a secret plan"
        );
    }
    // One that was changed on the phone is not shown.
    for path in &kept {
        let mut bytes = std::fs::read(path).unwrap();
        bytes[20] ^= 1;
        std::fs::write(path, bytes).unwrap();
    }
    assert!(attachments::contents(pair.db(), &folder, one).is_err());
    assert!(
        attachments::contents(pair.db(), &folder, 999)
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn d009_a_decrypted_copy_lasts_only_while_it_is_open() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let id = own_document(&pair, "../../plan.txt");
    let open = || {
        attachments::open_copy(pair.db(), &folder, id)
            .unwrap()
            .unwrap()
    };
    let (one, two) = (open(), open());
    // The sender's name for it, but never in another folder.
    assert_eq!(one.file_name().unwrap(), "plan.txt");
    assert!(one.starts_with(&folder));
    assert_eq!(std::fs::read(&one).unwrap(), b"a secret plan");
    // Closing one leaves the other, and so does a sweep while it is in use.
    attachments::close_copy(&folder, &one).unwrap();
    attachments::sweep(pair.db(), &folder).unwrap();
    assert!(!one.exists() && two.exists());
    // Closing twice does no harm.
    attachments::close_copy(&folder, &one).unwrap();
    // It goes with its message.
    pair.db()
        .run(|c| c.execute("DELETE FROM messages", []))
        .unwrap();
    attachments::sweep(pair.db(), &folder).unwrap();
    assert!(all_files(&folder).is_empty());
}

#[tokio::test]
async fn d009_what_was_open_when_the_app_stopped_is_removed_when_it_starts_and_not_before() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let copy = attachments::open_copy(pair.db(), &folder, own_document(&pair, "a.txt"))
        .unwrap()
        .unwrap();
    pair.they_send(
        1_000,
        DataMessage {
            attachments: vec![pointer("image/jpeg", 0)],
            is_view_once: Some(true),
            ..DataMessage::default()
        },
    );
    attachments::open_view_once(pair.db(), pair.stored(1_000).id).unwrap();
    let core = crate::ffi::Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    // The app or the extension reads messages while something is being shown.
    core.recent_messages(10).unwrap();
    assert!(copy.exists() && !pair.stored(1_000).deleted);
    core.started().unwrap();
    assert!(!copy.exists() && pair.stored(1_000).deleted);
    // The file itself stays.
    assert_eq!(all_files(&folder).len(), 1);
}

#[tokio::test]
async fn d012_a_message_with_a_photo_is_forwarded_with_its_photo_and_leaves_no_copy_behind() {
    let pair = pair().await;
    let folder = pair.directory.path().join("files");
    let photo = file(&pair, "a.jpg", "image/jpeg", &jpeg(Some(3), b""));
    let original = send::write_media(
        &pair.client,
        &pair.chat(),
        "look",
        None,
        media_of(&[photo], &folder, false),
    )
    .unwrap();
    let elsewhere = crate::messages::ChatId::Contact(
        libsignal_protocol::ServiceId::parse_from_service_id_string(
            &uuid::Uuid::from_u128(5).to_string(),
        )
        .unwrap(),
    );

    let copy = send::forward(&pair.client, &folder, original.id, &elsewhere).unwrap();

    assert_eq!(copy.body, "look");
    assert_eq!(copy.attachments.len(), 1);
    assert_ne!(copy.attachments[0].id, original.attachments[0].id);
    assert_eq!(copy.attachments[0].content_type, "image/jpeg");
    let leftovers: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("forward-"))
        .collect();
    assert!(leftovers.is_empty());
}
