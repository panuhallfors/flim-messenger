// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Flim's own transcription service, from the app's side (decision 027). The
//! invitation code is the credential of every request.

use std::time::Duration;

use reqwest::{StatusCode, header::AUTHORIZATION, multipart};

use crate::{
    Audio, Brief, Failure,
    wire::{BRIEF_PATH, BriefRequest, CHECK_PATH, CodeState, Refusal},
};

/// Where the service is.
pub const ADDRESS: &str = "https://summaries.flim.me";

const TIMEOUT: Duration = Duration::from_secs(120);

fn client() -> Result<reqwest::Client, Failure> {
    // No redirects at all: the code goes to this address and nowhere else.
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| Failure::General)
}

fn secure(base: &str) -> Result<String, Failure> {
    let base = base.trim_end_matches('/');
    let allowed = base.starts_with("https://");
    #[cfg(feature = "insecure-http-for-tests")]
    let allowed = allowed || base.starts_with("http://");
    if allowed {
        Ok(base.to_owned())
    } else {
        Err(Failure::WrongSettings)
    }
}

/// What a refusal means for Flim's service: no plans, so no allowance, and a
/// bad code is a refused sign-in.
async fn failure_of(response: reqwest::Response) -> Failure {
    match response.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Failure::SignInRefused,
        StatusCode::TOO_MANY_REQUESTS => Failure::TooManyRequests,
        StatusCode::PAYLOAD_TOO_LARGE => Failure::TooLong,
        StatusCode::BAD_REQUEST => match response.json::<Refusal>().await {
            Ok(Refusal {
                failure: Failure::TooLong,
            }) => Failure::TooLong,
            _ => Failure::ServiceFault,
        },
        _ => Failure::ServiceFault,
    }
}

/// Makes a brief with Flim's service: one request, with the audio, the chat
/// context and the code.
pub async fn make(
    base: &str,
    code: &str,
    audio: &Audio,
    request: &BriefRequest,
) -> Result<Brief, Failure> {
    let url = format!("{}{BRIEF_PATH}", secure(base)?);
    let form = multipart::Form::new()
        .part(
            "audio",
            multipart::Part::bytes(audio.bytes.clone())
                .file_name("voice")
                .mime_str(&audio.content_type)
                .map_err(|_| Failure::General)?,
        )
        .text(
            "request",
            serde_json::to_string(request).map_err(|_| Failure::General)?,
        );
    let response = client()?
        .post(url)
        .header(AUTHORIZATION, format!("Bearer {code}"))
        .multipart(form)
        .send()
        .await
        .map_err(|_| Failure::NoAnswer)?;
    if !response.status().is_success() {
        return Err(failure_of(response).await);
    }
    let brief: Brief = response.json().await.map_err(|_| Failure::UnusableAnswer)?;
    Ok(brief)
}

/// Asks whether a code is in use, without sending a voice message.
pub async fn check(base: &str, code: &str) -> Result<CodeState, Failure> {
    let url = format!("{}{CHECK_PATH}", secure(base)?);
    let response = client()?
        .post(url)
        .header(AUTHORIZATION, format!("Bearer {code}"))
        .send()
        .await
        .map_err(|_| Failure::NoAnswer)?;
    match response.status() {
        status if status.is_success() => response.json().await.map_err(|_| Failure::UnusableAnswer),
        StatusCode::TOO_MANY_REQUESTS => Err(Failure::TooManyRequests),
        _ => Err(Failure::ServiceFault),
    }
}
