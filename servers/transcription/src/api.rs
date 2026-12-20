// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the app asks of the service. Nothing in here writes down a request:
//! not the audio, not the text, not the invitation code, not the source.

use std::{net::SocketAddr, sync::Arc, time::Instant};

use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::{
        ConnectInfo, DefaultBodyLimit, Extension, Multipart, State, multipart::MultipartError,
    },
    http::{HeaderMap, StatusCode, header},
    routing::post,
};
use flim_brief::{
    Audio, Brief, ContextItem, Failure,
    wire::{BRIEF_PATH, BriefRequest, CHECK_PATH, CodeState, LONGEST_AUDIO_SECONDS, Refusal},
};

use crate::{limits::Limits, store::Store};

/// The most a request may carry: 30 minutes of audio at a generous rate.
const LARGEST_REQUEST: usize = 64 * 1024 * 1024;

/// How a brief is made. The real one asks Cortecs; tests put their own here.
#[async_trait]
pub trait Maker: Send + Sync {
    async fn make(&self, audio: &Audio, context: &[ContextItem]) -> Result<Brief, Failure>;
}

pub struct Service {
    store: Store,
    maker: Arc<dyn Maker>,
    limits: Limits,
    /// Whether the source of a request is in `X-Forwarded-For`, set by the
    /// reverse proxy in front of the service (decision 007).
    trust_proxy: bool,
}

impl Service {
    pub fn new(
        store: Store,
        maker: Arc<dyn Maker>,
        limits: Limits,
        trust_proxy: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            store,
            maker,
            limits,
            trust_proxy,
        })
    }
}

pub fn router(service: Arc<Service>) -> Router {
    Router::new()
        .route(CHECK_PATH, post(check))
        .route(BRIEF_PATH, post(brief))
        .layer(DefaultBodyLimit::max(LARGEST_REQUEST))
        .with_state(service)
}

fn source(service: &Service, headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
    if service.trust_proxy
        && let Some(address) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|list| list.rsplit(',').next())
            .map(|text| text.trim().to_owned())
    {
        return address;
    }
    peer.map(|peer| peer.ip().to_string()).unwrap_or_default()
}

fn code_of(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(|code| code.trim().to_owned())
}

fn refuse(failure: Failure, status: StatusCode) -> (StatusCode, Json<Refusal>) {
    (status, Json(Refusal { failure }))
}

async fn check(
    State(service): State<Arc<Service>>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<CodeState>, StatusCode> {
    let source = source(&service, &headers, peer.map(|Extension(ConnectInfo(a))| a));
    if !service.limits.allow(&source, Instant::now()) {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }
    let code = code_of(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let state = service
        .store
        .state(&code)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(state))
}

async fn brief(
    State(service): State<Arc<Service>>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    mut form: Multipart,
) -> Result<Json<Brief>, (StatusCode, Json<Refusal>)> {
    let source = source(&service, &headers, peer.map(|Extension(ConnectInfo(a))| a));
    if !service.limits.allow(&source, Instant::now()) {
        return Err(refuse(
            Failure::TooManyRequests,
            StatusCode::TOO_MANY_REQUESTS,
        ));
    }
    let valid = match code_of(&headers) {
        Some(code) => service
            .store
            .state(&code)
            .await
            .map(|state| state == CodeState::Valid),
        None => Ok(false),
    };
    match valid {
        Ok(true) => {}
        Ok(false) => return Err(refuse(Failure::SignInRefused, StatusCode::UNAUTHORIZED)),
        Err(_) => {
            return Err(refuse(
                Failure::ServiceFault,
                StatusCode::INTERNAL_SERVER_ERROR,
            ));
        }
    }
    let bad = || refuse(Failure::ServiceFault, StatusCode::BAD_REQUEST);
    // A recording too large for a request is also too long.
    let unread = |error: MultipartError| match error.status() {
        StatusCode::PAYLOAD_TOO_LARGE => refuse(Failure::TooLong, StatusCode::PAYLOAD_TOO_LARGE),
        _ => bad(),
    };
    let mut audio = None;
    let mut request = BriefRequest::default();
    while let Some(field) = form.next_field().await.map_err(unread)? {
        match field.name() {
            Some("audio") => {
                let content_type = field.content_type().unwrap_or("audio/mp4").to_owned();
                let bytes = field.bytes().await.map_err(unread)?.to_vec();
                audio = Some(Audio {
                    bytes,
                    content_type,
                });
            }
            Some("request") => {
                let text = field.text().await.map_err(unread)?;
                request = serde_json::from_str(&text).map_err(|_| bad())?;
            }
            _ => {}
        }
    }
    let audio = audio.ok_or_else(bad)?;
    // What the recording itself says counts before what the app says.
    if flim_brief::audio_seconds(&audio.bytes)
        .or(request.duration_seconds)
        .is_some_and(|seconds| seconds > LONGEST_AUDIO_SECONDS)
    {
        return Err(refuse(Failure::TooLong, StatusCode::BAD_REQUEST));
    }
    match service.maker.make(&audio, &request.context).await {
        Ok(brief) => Ok(Json(brief)),
        Err(Failure::TooLong) => Err(refuse(Failure::TooLong, StatusCode::BAD_REQUEST)),
        Err(Failure::TooManyRequests) => Err(refuse(
            Failure::TooManyRequests,
            StatusCode::TOO_MANY_REQUESTS,
        )),
        Err(Failure::NoAnswer) => Err(refuse(Failure::NoAnswer, StatusCode::GATEWAY_TIMEOUT)),
        Err(Failure::UnusableAnswer) => {
            Err(refuse(Failure::UnusableAnswer, StatusCode::BAD_GATEWAY))
        }
        // Our own key or settings being wrong is the service's fault, not the user's.
        Err(_) => Err(refuse(Failure::ServiceFault, StatusCode::BAD_GATEWAY)),
    }
}
