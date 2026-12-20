// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! What the apps ask of the relay (decision 022). A ring is answered the same
//! way whatever happens to it, and the answer is given before anything is
//! looked up, so that the sender learns nothing about a token.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{delete, get, post, put},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use tokio::task::JoinSet;

use crate::{
    limits::Limits,
    push::{Outcome, Pusher, Service},
    store::{self, Store},
};

pub struct Relay {
    store: Store,
    pusher: Arc<dyn Pusher>,
    limits: Limits,
    /// Pushes on their way. A ring is answered before its push is made.
    tasks: Mutex<JoinSet<()>>,
    /// Whether the source of a request is in `X-Forwarded-For`, set by the
    /// reverse proxy in front of the relay (decision 007).
    trust_proxy: bool,
}

impl Relay {
    pub fn new(
        store: Store,
        pusher: Arc<dyn Pusher>,
        limits: Limits,
        trust_proxy: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            store,
            pusher,
            limits,
            tasks: Mutex::default(),
            trust_proxy,
        })
    }

    /// Waits until the pushes started so far are made. For tests and shutdown.
    pub async fn settle(&self) {
        loop {
            let task = {
                let mut tasks = self.tasks.lock().unwrap_or_else(|p| p.into_inner());
                tasks.try_join_next()
            };
            match task {
                Some(_) => {}
                None => {
                    let empty = self
                        .tasks
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .is_empty();
                    if empty {
                        return;
                    }
                    tokio::task::yield_now().await;
                }
            }
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }
}

pub fn router(relay: Arc<Relay>) -> Router {
    Router::new()
        .route("/v1/health", get(|| async { StatusCode::OK }))
        .route("/v1/registrations", post(register).delete(unregister))
        .route("/v1/registrations/address", put(change_address))
        .route("/v1/tokens/{hash}", put(add_token))
        .route("/v1/tokens/{hash}", delete(remove_token))
        .route("/v1/ring", post(ring))
        .layer(DefaultBodyLimit::max(4 * 1024))
        .with_state(relay)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn failed(_: store::Error) -> StatusCode {
    // Nothing is said about why, and nothing is logged.
    StatusCode::INTERNAL_SERVER_ERROR
}

fn valid_service(name: &str) -> Option<Service> {
    Service::from_name(name)
}

/// Apple's are hexadecimal, and Google's have a few signs more. Nothing that
/// means something in an address on the web, because Apple's goes into one.
fn valid_address(address: &str) -> bool {
    (1..=512).contains(&address.len())
        && address
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:".contains(&b))
}

#[derive(Deserialize)]
struct AddressBody {
    push_address: String,
    service: String,
}

#[derive(Serialize)]
struct Registered {
    credential: String,
}

async fn register(
    State(relay): State<Arc<Relay>>,
    Json(body): Json<AddressBody>,
) -> Result<(StatusCode, Json<Registered>), StatusCode> {
    let service = valid_service(&body.service).ok_or(StatusCode::BAD_REQUEST)?;
    if !valid_address(&body.push_address) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut credential = [0_u8; 32];
    rand::rng().fill_bytes(&mut credential);
    relay
        .store
        .register(&credential, &body.push_address, service)
        .await
        .map_err(failed)?;
    let _ = relay.store.count("registrations").await;
    Ok((
        StatusCode::CREATED,
        Json(Registered {
            credential: URL_SAFE_NO_PAD.encode(credential),
        }),
    ))
}

/// The registration of the credential in the request. An unknown one is 401,
/// which tells the app to register again with the same tokens.
async fn authorised(relay: &Relay, headers: &HeaderMap) -> Result<i64, StatusCode> {
    let credential = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(|value| URL_SAFE_NO_PAD.decode(value).ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;
    relay
        .store
        .registration(&credential)
        .await
        .map_err(failed)?
        .ok_or(StatusCode::UNAUTHORIZED)
}

async fn change_address(
    State(relay): State<Arc<Relay>>,
    headers: HeaderMap,
    Json(body): Json<AddressBody>,
) -> Result<StatusCode, StatusCode> {
    let id = authorised(&relay, &headers).await?;
    let service = valid_service(&body.service).ok_or(StatusCode::BAD_REQUEST)?;
    if !valid_address(&body.push_address) {
        return Err(StatusCode::BAD_REQUEST);
    }
    relay
        .store
        .update_address(id, &body.push_address, service)
        .await
        .map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unregister(
    State(relay): State<Arc<Relay>>,
    headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
    let id = authorised(&relay, &headers).await?;
    relay.store.remove(id).await.map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

fn token_hash(text: &str) -> Result<Vec<u8>, StatusCode> {
    let bytes = URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if bytes.len() == 32 {
        Ok(bytes)
    } else {
        Err(StatusCode::BAD_REQUEST)
    }
}

#[derive(Deserialize, Default)]
struct TokenBody {
    /// Milliseconds since 1970, from when the token works. Omitted: at once.
    start_at: Option<i64>,
}

async fn add_token(
    State(relay): State<Arc<Relay>>,
    headers: HeaderMap,
    Path(hash): Path<String>,
    body: Option<Json<TokenBody>>,
) -> Result<StatusCode, StatusCode> {
    let id = authorised(&relay, &headers).await?;
    let hash = token_hash(&hash)?;
    let start_at = body
        .and_then(|Json(body)| body.start_at)
        .unwrap_or(0)
        .max(0);
    // A token another registration holds is refused, so that nobody takes
    // over someone else's.
    if relay
        .store
        .add_token(id, &hash, start_at)
        .await
        .map_err(failed)?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::CONFLICT)
    }
}

async fn remove_token(
    State(relay): State<Arc<Relay>>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let id = authorised(&relay, &headers).await?;
    relay
        .store
        .remove_token(id, &token_hash(&hash)?)
        .await
        .map_err(failed)?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct RingBody {
    token: String,
}

fn source_of(relay: &Relay, headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
    if relay.trust_proxy
        && let Some(last) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.rsplit(',').next())
    {
        return last.trim().to_owned();
    }
    peer.map_or_else(String::new, |peer| peer.ip().to_string())
}

/// The same answer for every token: known, unknown, removed, not started,
/// limited or broken. The push, if there is one, is made afterwards.
async fn ring(
    State(relay): State<Arc<Relay>>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Result<Json<RingBody>, axum::extract::rejection::JsonRejection>,
) -> StatusCode {
    let Ok(Json(body)) = body else {
        return StatusCode::ACCEPTED;
    };
    let Ok(token) = URL_SAFE_NO_PAD.decode(&body.token) else {
        return StatusCode::ACCEPTED;
    };
    if token.len() < 16 || token.len() > 64 {
        return StatusCode::ACCEPTED;
    }
    let hash = store::hash(&token);
    let source = source_of(
        &relay,
        &headers,
        peer.map(|Extension(ConnectInfo(peer))| peer),
    );
    if !relay.limits.allow(&hash, &source, Instant::now()) {
        return StatusCode::ACCEPTED;
    }
    let work = relay.clone();
    let mut tasks = relay.tasks.lock().unwrap_or_else(|p| p.into_inner());
    // Finished ones are collected so that the set does not grow.
    while tasks.try_join_next().is_some() {}
    tasks.spawn(async move {
        let Ok(Some(target)) = work.store.target(&hash, now_ms()).await else {
            return;
        };
        match work.pusher.push(target.service, &target.push_address).await {
            Outcome::Sent => {
                let _ = work.store.count("rings").await;
            }
            Outcome::Gone => {
                // Apple or Google says the address is no more: erase it.
                let _ = work.store.remove(target.registration_id).await;
                let _ = work.store.count("registrations_gone").await;
            }
            Outcome::Failed => {
                let _ = work.store.count("rings_failed").await;
            }
        }
    });
    StatusCode::ACCEPTED
}
