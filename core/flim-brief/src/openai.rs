// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! An OpenAI-compatible service (decision 025): the transcript first, then the
//! title and summary. If either fails there is no result. Only `https`, and a
//! redirect to another host is never followed, so that a key never goes
//! elsewhere.

use std::time::Duration;

use reqwest::{StatusCode, header::AUTHORIZATION, multipart, redirect};
use serde::Deserialize;

use crate::{Audio, Brief, ContextItem, Failure};

const TIMEOUT: Duration = Duration::from_secs(120);

/// The exact system message (decision 025). Changing what it asks for needs a
/// new decision.
///
/// This is the prompt for custom servers. Flim's own transcription service has
/// a similar prompt of its own, `SYSTEM_MESSAGE` in
/// `servers/transcription/src/cortecs.rs`. When one is updated, consider
/// whether the other needs the same change.
pub const CUSTOM_SERVER_SYSTEM_MESSAGE: &str = "Below is a transcription of a voice message from a person to another person, with optional surrounding chat context. Please create a title (maximum four words, maximum 35 characters), and a short summary (the summary should be maximum four short sentences, and maximum 20 words, and maximum 160 characters) about what is covered in the message. Write both the title and the summary in the same language as the voice message transcript. Use the same tone of voice as the sender has in the original voice message; if the original message is informal, then also write informally. Do not refer to who is the one sending the message (example: instead of saying 'The speaker likes roses', just write 'I like roses'). Only capitalize the first letter of the title (apart from names of course). If you cannot find the title, just write an empty string. If you cannot find the summary, just write an empty string. Use the chat context only to place what was said; do not invent spoken words that are not in the transcript. Reply with only a JSON object with string fields \"title\" and \"summary\", and nothing else.";

/// What the user has set up for a custom server (decision 024).
#[derive(Clone)]
pub struct Settings {
    pub transcription_address: String,
    pub transcription_key: String,
    pub transcription_model: String,
    pub summary_address: String,
    pub summary_key: String,
    pub summary_model: String,
    /// What the model is told. A custom server gets [`CUSTOM_SERVER_SYSTEM_MESSAGE`];
    /// Flim's own service has a text of its own (decision 027).
    pub system_message: String,
    /// More fields for the summary request, which a router may need (Flim's
    /// service tells Cortecs where it may send the text). None for a custom server.
    pub summary_extra: Option<serde_json::Map<String, serde_json::Value>>,
}

#[derive(Clone, Copy)]
enum Path {
    Transcriptions,
    Completions,
}

/// The address to call: slashes at the end and a pasted full path removed,
/// `/v1` added if it is not there. `http` is wrong settings and no request is
/// made.
fn address(entered: &str, path: Path) -> Result<url::Url, Failure> {
    let mut text = entered.trim().trim_end_matches('/').to_owned();
    for tail in ["/audio/transcriptions", "/chat/completions"] {
        if let Some(stripped) = text.strip_suffix(tail) {
            text = stripped.trim_end_matches('/').to_owned();
        }
    }
    if !text.ends_with("/v1") {
        text.push_str("/v1");
    }
    text.push_str(match path {
        Path::Transcriptions => "/audio/transcriptions",
        Path::Completions => "/chat/completions",
    });
    let url = url::Url::parse(&text).map_err(|_| Failure::WrongSettings)?;
    let secure = url.scheme() == "https";
    #[cfg(feature = "insecure-http-for-tests")]
    let secure = secure || url.scheme() == "http";
    if secure && url.host_str().is_some() {
        Ok(url)
    } else {
        Err(Failure::WrongSettings)
    }
}

fn client() -> Result<reqwest::Client, Failure> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        // A redirect to another host would carry the key there.
        .redirect(redirect::Policy::custom(|attempt| {
            let same = attempt
                .previous()
                .last()
                .is_some_and(|previous| previous.host_str() == attempt.url().host_str());
            if same && attempt.previous().len() < 3 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|_| Failure::General)
}

fn says_allowance_used_up(body: &str) -> bool {
    let body = body.to_lowercase();
    [
        "insufficient_quota",
        "quota",
        "allowance",
        "credit",
        "billing",
        "balance",
    ]
    .iter()
    .any(|word| body.contains(word))
}

/// What a refusal means.
async fn failure_of(response: reqwest::Response) -> Failure {
    let status = response.status();
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Failure::SignInRefused,
        StatusCode::TOO_MANY_REQUESTS => {
            let body = response.text().await.unwrap_or_default();
            if says_allowance_used_up(&body) {
                Failure::AllowanceUsedUp
            } else {
                Failure::TooManyRequests
            }
        }
        StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY => {
            Failure::WrongSettings
        }
        // A redirect that was not followed is not an answer we can use.
        status if status.is_redirection() => Failure::UnusableAnswer,
        _ => Failure::ServiceFault,
    }
}

fn no_answer(_: reqwest::Error) -> Failure {
    Failure::NoAnswer
}

#[derive(Deserialize)]
struct Transcription {
    text: String,
}

async fn transcribe(settings: &Settings, audio: &Audio) -> Result<String, Failure> {
    let url = address(&settings.transcription_address, Path::Transcriptions)?;
    let file = multipart::Part::bytes(audio.bytes.clone())
        .file_name("voice")
        .mime_str(&audio.content_type)
        .map_err(|_| Failure::General)?;
    // No language is sent: the server detects it.
    let form = multipart::Form::new()
        .part("file", file)
        .text("model", settings.transcription_model.clone())
        .text("response_format", "json");
    let response = client()?
        .post(url)
        .header(
            AUTHORIZATION,
            format!("Bearer {}", settings.transcription_key),
        )
        .multipart(form)
        .send()
        .await
        .map_err(no_answer)?;
    if !response.status().is_success() {
        return Err(failure_of(response).await);
    }
    let body = response.text().await.map_err(no_answer)?;
    // JSON with a `text` field, or plain text.
    let text = match serde_json::from_str::<Transcription>(&body) {
        Ok(parsed) => parsed.text,
        Err(_) if body.trim_start().starts_with('{') => return Err(Failure::UnusableAnswer),
        Err(_) => body,
    };
    let text = text.trim().to_owned();
    if text.is_empty() {
        Err(Failure::UnusableAnswer)
    } else {
        Ok(text)
    }
}

/// The user message, in the shape decision 025 gives.
pub fn user_message(transcript: &str, context: &[ContextItem]) -> String {
    let mut text = format!("Transcript:\n{transcript}\n\nChat context:\n");
    for item in context {
        if item.reply_target {
            text.push_str("Reply target: yes\n");
        }
        text.push_str(&format!("Sender: {}\nText: {}\n\n", item.sender, item.text));
    }
    text
}

#[derive(Deserialize)]
struct Completion {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    content: Option<String>,
}

#[derive(Deserialize)]
struct TitleAndSummary {
    title: String,
    summary: String,
}

/// Reads the JSON object from a model's answer. Some models put it in a code
/// block, so that is taken off first.
pub fn read_title_and_summary(content: &str) -> Result<(String, String), Failure> {
    let trimmed = content.trim();
    let inner = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .and_then(|rest| rest.strip_suffix("```"))
        .unwrap_or(trimmed)
        .trim();
    serde_json::from_str::<TitleAndSummary>(inner)
        .map(|parsed| (parsed.title, parsed.summary))
        .map_err(|_| Failure::UnusableAnswer)
}

async fn summarise(
    settings: &Settings,
    transcript: &str,
    context: &[ContextItem],
) -> Result<(String, String), Failure> {
    let url = address(&settings.summary_address, Path::Completions)?;
    let mut body = serde_json::json!({
        "model": settings.summary_model,
        "messages": [
            {"role": "system", "content": settings.system_message},
            {"role": "user", "content": user_message(transcript, context)},
        ],
    });
    if let (Some(extra), Some(fields)) = (&settings.summary_extra, body.as_object_mut()) {
        fields.extend(extra.clone());
    }
    let response = client()?
        .post(url)
        .header(AUTHORIZATION, format!("Bearer {}", settings.summary_key))
        .json(&body)
        .send()
        .await
        .map_err(no_answer)?;
    if !response.status().is_success() {
        return Err(failure_of(response).await);
    }
    let completion: Completion = response.json().await.map_err(|_| Failure::UnusableAnswer)?;
    let content = completion
        .choices
        .into_iter()
        .next()
        .and_then(|choice| choice.message.content)
        .ok_or(Failure::UnusableAnswer)?;
    read_title_and_summary(&content)
}

/// One attempt: the transcript, then the title and summary. The texts are not
/// yet cut; [`Brief::limited`] does that where they are shown.
pub async fn make(
    settings: &Settings,
    audio: &Audio,
    context: &[ContextItem],
) -> Result<Brief, Failure> {
    // Both addresses are checked before anything is sent anywhere.
    address(&settings.transcription_address, Path::Transcriptions)?;
    address(&settings.summary_address, Path::Completions)?;
    let transcript = transcribe(settings, audio).await?;
    let (title, summary) = summarise(settings, &transcript, context).await?;
    Ok(Brief {
        title,
        summary,
        transcript,
    })
}

#[cfg(test)]
mod addresses {
    use super::*;

    #[test]
    fn d025_an_address_gets_v1_and_the_path_once() {
        let t = |text: &str| address(text, Path::Transcriptions).unwrap().to_string();
        assert_eq!(
            t("https://api.cortecs.ai/v1"),
            "https://api.cortecs.ai/v1/audio/transcriptions"
        );
        assert_eq!(
            t("https://api.cortecs.ai/v1/"),
            "https://api.cortecs.ai/v1/audio/transcriptions"
        );
        assert_eq!(
            t("https://api.cortecs.ai"),
            "https://api.cortecs.ai/v1/audio/transcriptions"
        );
        assert_eq!(
            t("https://x.example/v1/audio/transcriptions"),
            "https://x.example/v1/audio/transcriptions"
        );
        assert_eq!(
            t("https://x.example/v1/chat/completions/"),
            "https://x.example/v1/audio/transcriptions"
        );
        assert_eq!(
            address("https://x.example/api", Path::Completions)
                .unwrap()
                .to_string(),
            "https://x.example/api/v1/chat/completions"
        );
    }
}
