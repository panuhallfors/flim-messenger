// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Decision 025: a custom OpenAI-compatible server, here a small fake one.

use std::sync::{Arc, Mutex};

use flim_brief::{
    Audio, Brief, ContextItem, Failure, SUMMARY_MAX, TITLE_MAX, cut,
    openai::{self, Settings},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[derive(Clone, Debug)]
struct Seen {
    path: String,
    headers: String,
    body: Vec<u8>,
}

type Handler = Arc<dyn Fn(&Seen) -> (u16, String, Vec<(String, String)>) + Send + Sync>;

/// A server that writes down what it was asked and answers as `handler` says.
async fn serve(handler: Handler) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let log = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let (handler, log) = (handler.clone(), log.clone());
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut chunk = [0_u8; 16384];
                let (head_end, length) = loop {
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
                            break (at, length);
                        }
                    }
                };
                let head = String::from_utf8_lossy(&data[..head_end]).into_owned();
                let path = head
                    .lines()
                    .next()
                    .unwrap()
                    .split(' ')
                    .nth(1)
                    .unwrap()
                    .to_owned();
                let seen = Seen {
                    path,
                    headers: head.to_lowercase(),
                    body: data[head_end + 4..head_end + 4 + length].to_vec(),
                };
                log.lock().unwrap().push(seen.clone());
                let (status, body, extra) = handler(&seen);
                let extra: String = extra.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n{extra}\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });
    (address, seen)
}

fn ok(body: &str) -> (u16, String, Vec<(String, String)>) {
    (200, body.to_owned(), vec![])
}

fn settings(base: &str) -> Settings {
    Settings {
        transcription_address: base.to_owned(),
        transcription_key: "key-for-listening".into(),
        transcription_model: "listen-1".into(),
        summary_address: base.to_owned(),
        summary_key: "key-for-writing".into(),
        summary_model: "write-1".into(),
        summary_extra: None,
        system_message: openai::CUSTOM_SERVER_SYSTEM_MESSAGE.into(),
    }
}

fn audio() -> Audio {
    Audio {
        bytes: vec![1, 2, 3, 4],
        content_type: "audio/mp4".into(),
    }
}

fn context() -> Vec<ContextItem> {
    vec![
        ContextItem {
            reply_target: true,
            sender: "Anni".into(),
            text: "Are we still on for Friday?".into(),
        },
        ContextItem {
            reply_target: false,
            sender: "Juho".into(),
            text: "Photo".into(),
        },
    ]
}

fn good(seen: &Seen) -> (u16, String, Vec<(String, String)>) {
    if seen.path.ends_with("/audio/transcriptions") {
        ok(r#"{"text":"  Yes, see you at six.  "}"#)
    } else {
        ok(
            r#"{"choices":[{"message":{"content":"{\"title\":\"Friday plans\",\"summary\":\"Yes, see you at six.\"}"}}]}"#,
        )
    }
}

#[tokio::test]
async fn d025_a_brief_is_two_requests_in_order_with_each_key_to_its_own_request() {
    let (base, seen) = serve(Arc::new(good)).await;
    let brief = openai::make(&settings(&format!("{base}/v1")), &audio(), &context())
        .await
        .unwrap();
    assert_eq!(
        brief,
        Brief {
            title: "Friday plans".into(),
            summary: "Yes, see you at six.".into(),
            transcript: "Yes, see you at six.".into()
        }
    );
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].path, "/v1/audio/transcriptions");
    assert!(
        seen[0]
            .headers
            .contains("authorization: bearer key-for-listening")
    );
    assert!(!seen[0].headers.contains("key-for-writing"));
    let form = String::from_utf8_lossy(&seen[0].body);
    for part in [
        "name=\"file\"",
        "name=\"model\"",
        "listen-1",
        "name=\"response_format\"",
        "json",
    ] {
        assert!(form.contains(part), "{part}");
    }
    assert!(!form.contains("language"));
    assert_eq!(seen[1].path, "/v1/chat/completions");
    assert!(
        seen[1]
            .headers
            .contains("authorization: bearer key-for-writing")
    );
    assert!(!seen[1].headers.contains("key-for-listening"));
}

#[tokio::test]
async fn d025_the_prompt_is_the_exact_one_with_the_transcript_and_the_context_in_order() {
    let (base, seen) = serve(Arc::new(good)).await;
    openai::make(&settings(&base), &audio(), &context())
        .await
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(&seen.lock().unwrap()[1].body).unwrap();
    assert_eq!(body["model"], "write-1");
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(
        body["messages"][0]["content"],
        openai::CUSTOM_SERVER_SYSTEM_MESSAGE
    );
    assert!(openai::CUSTOM_SERVER_SYSTEM_MESSAGE.ends_with("and nothing else."));
    assert_eq!(
        body["messages"][1]["content"],
        "Transcript:\nYes, see you at six.\n\nChat context:\nReply target: yes\nSender: Anni\nText: Are we still on for Friday?\n\nSender: Juho\nText: Photo\n\n"
    );
    // With no context the heading is still there.
    assert_eq!(
        openai::user_message("Hi", &[]),
        "Transcript:\nHi\n\nChat context:\n"
    );
}

#[tokio::test]
async fn d025_plain_text_is_a_transcript_and_an_empty_one_is_unusable() {
    let plain: Handler = Arc::new(|seen| {
        if seen.path.ends_with("/audio/transcriptions") {
            ok("Just words")
        } else {
            good(seen)
        }
    });
    let (base, _) = serve(plain).await;
    assert_eq!(
        openai::make(&settings(&base), &audio(), &[])
            .await
            .unwrap()
            .transcript,
        "Just words"
    );
    let empty: Handler = Arc::new(|_| ok(r#"{"text":"   "}"#));
    let (base, _) = serve(empty).await;
    assert_eq!(
        openai::make(&settings(&base), &audio(), &[])
            .await
            .unwrap_err(),
        Failure::UnusableAnswer
    );
}

#[tokio::test]
async fn d025_the_answer_of_the_model_may_be_in_a_code_block_and_empty_strings_are_allowed() {
    assert_eq!(
        openai::read_title_and_summary("```json\n{\"title\":\"\",\"summary\":\"\"}\n```").unwrap(),
        (String::new(), String::new())
    );
    for bad in ["not json", "{\"title\":\"a\"}", "[]", ""] {
        assert_eq!(
            openai::read_title_and_summary(bad).unwrap_err(),
            Failure::UnusableAnswer,
            "{bad}"
        );
    }
    let handler: Handler = Arc::new(|seen| {
        if seen.path.ends_with("/audio/transcriptions") {
            good(seen)
        } else {
            ok(r#"{"choices":[]}"#)
        }
    });
    let (base, _) = serve(handler).await;
    assert_eq!(
        openai::make(&settings(&base), &audio(), &[])
            .await
            .unwrap_err(),
        Failure::UnusableAnswer
    );
}

#[tokio::test]
async fn d025_each_refusal_gives_the_matching_reason() {
    for (status, body, expected) in [
        (401, "", Failure::SignInRefused),
        (403, "", Failure::SignInRefused),
        (
            429,
            r#"{"error":{"code":"insufficient_quota"}}"#,
            Failure::AllowanceUsedUp,
        ),
        (429, "slow down", Failure::TooManyRequests),
        (400, "", Failure::WrongSettings),
        (404, "", Failure::WrongSettings),
        (422, "", Failure::WrongSettings),
        (500, "", Failure::ServiceFault),
        (503, "", Failure::ServiceFault),
    ] {
        let handler: Handler = Arc::new(move |_| (status, body.to_owned(), vec![]));
        let (base, _) = serve(handler).await;
        assert_eq!(
            openai::make(&settings(&base), &audio(), &[])
                .await
                .unwrap_err(),
            expected,
            "{status} {body}"
        );
    }
    // Nobody there.
    let gone = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    assert_eq!(
        openai::make(&settings(&gone), &audio(), &[])
            .await
            .unwrap_err(),
        Failure::NoAnswer
    );
}

#[tokio::test]
async fn d025_a_redirect_to_another_host_is_not_followed_and_the_key_goes_nowhere_else() {
    let (elsewhere, elsewhere_seen) = serve(Arc::new(good)).await;
    // The same machine under another name is another host.
    let other = elsewhere.replace("127.0.0.1", "localhost");
    let handler: Handler = Arc::new(move |_| {
        (
            307,
            String::new(),
            vec![(
                "location".into(),
                format!("{other}/v1/audio/transcriptions"),
            )],
        )
    });
    let (base, _) = serve(handler).await;
    assert_eq!(
        openai::make(&settings(&base), &audio(), &[])
            .await
            .unwrap_err(),
        Failure::UnusableAnswer
    );
    assert!(elsewhere_seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn d025_wrong_settings_make_no_request_at_all() {
    let (base, seen) = serve(Arc::new(good)).await;
    let mut wrong = settings(&base);
    wrong.summary_address = "not an address".into();
    assert_eq!(
        openai::make(&wrong, &audio(), &[]).await.unwrap_err(),
        Failure::WrongSettings
    );
    // Neither request was made, not even the first.
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn d023_texts_are_cut_at_the_limits_counting_what_the_reader_sees() {
    assert_eq!(cut("short", 40), "short");
    let long = "a".repeat(50);
    let cut_title = cut(&long, TITLE_MAX);
    assert_eq!(cut_title.chars().count(), TITLE_MAX);
    assert!(cut_title.ends_with('…'));
    // An emoji with a skin tone, and a flag, are one character each.
    let emoji = "👍🏽".repeat(TITLE_MAX);
    assert_eq!(cut(&emoji, TITLE_MAX), emoji);
    assert_eq!(
        cut(&"🇫🇮".repeat(41), TITLE_MAX)
            .chars()
            .filter(|c| *c == '…')
            .count(),
        1
    );
    let brief = Brief {
        title: "t".repeat(60),
        summary: "s".repeat(200),
        transcript: "x".repeat(500),
    }
    .limited();
    assert_eq!(
        (
            brief.title.chars().count(),
            brief.summary.chars().count(),
            brief.transcript.len()
        ),
        (TITLE_MAX, SUMMARY_MAX, 500)
    );
}
