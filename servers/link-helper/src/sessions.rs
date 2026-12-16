// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The HTTP interface and the sessions behind it.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use uuid::Uuid;

use crate::signal::{self, Event};

/// A session ends after this, or as soon as the reply is picked up.
const LIFETIME: Duration = Duration::from_secs(600);
/// A reply is held this long after it arrives. Signal stops accepting it after
/// somewhere between 300 and 600 seconds (decision 008).
const HOLD: Duration = Duration::from_secs(240);
/// A new code this often. The previous connection stays until Signal closes it.
const RENEW: Duration = Duration::from_secs(45);
/// Guards memory against a flood of sessions.
const MOST_SESSIONS: usize = 1000;

struct Session {
    token: String,
    created: Instant,
    address: Option<String>,
    /// Signal's reply and when it arrived.
    reply: Option<(Vec<u8>, Instant)>,
}

#[derive(Clone, Default)]
pub struct Sessions(Arc<Mutex<HashMap<Uuid, Session>>>);

impl Sessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<Uuid, Session>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn drop_old(&self) {
        self.lock().retain(|_, s| {
            s.created.elapsed() < LIFETIME
                && s.reply
                    .as_ref()
                    .is_none_or(|(_, arrived)| arrived.elapsed() < HOLD)
        });
    }

    /// Adds a session and returns its id and pick-up token.
    fn add(&self) -> Option<(Uuid, String)> {
        self.drop_old();
        let mut sessions = self.lock();
        if sessions.len() >= MOST_SESSIONS {
            return None;
        }
        let id = Uuid::new_v4();
        let token = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        sessions.insert(
            id,
            Session {
                token: token.clone(),
                created: Instant::now(),
                address: None,
                reply: None,
            },
        );
        Some((id, token))
    }

    /// Runs `f` on a session whose token matches. An unknown session and a
    /// wrong token look the same.
    fn with<T>(&self, id: Uuid, headers: &HeaderMap, f: impl FnOnce(&Session) -> T) -> Option<T> {
        self.drop_old();
        let token = headers
            .get(AUTHORIZATION)?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")?;
        self.lock()
            .get(&id)
            .filter(|session| session.token == token)
            .map(f)
    }

    fn waiting(&self, id: Uuid) -> bool {
        self.lock()
            .get(&id)
            .is_some_and(|s| s.reply.is_none() && s.created.elapsed() < LIFETIME)
    }

    fn receive(&self, id: Uuid, event: Event) {
        if let Some(session) = self.lock().get_mut(&id) {
            match event {
                Event::Address(address) => session.address = Some(address),
                // One reply per session.
                Event::Reply(reply) => {
                    session.reply.get_or_insert((reply, Instant::now()));
                }
            }
        }
    }

    /// Holds linking connections for a session until it has its reply or ends.
    async fn hold(self, id: Uuid, client: reqwest::Client) {
        while self.waiting(id) {
            let (sessions, client) = (self.clone(), client.clone());
            tokio::spawn(async move {
                // A failed connection is replaced by the next one.
                let _ = signal::listen(&client, |event| sessions.receive(id, event)).await;
            });
            tokio::time::sleep(RENEW).await;
        }
    }
}

#[derive(Clone)]
struct App {
    sessions: Sessions,
    client: reqwest::Client,
}

pub fn router(sessions: Sessions) -> Router {
    Router::new()
        .route("/v1/sessions", post(create))
        .route("/v1/sessions/{id}/address", get(address))
        .route("/v1/sessions/{id}/reply", get(reply))
        .with_state(App {
            sessions,
            client: signal::client(),
        })
}

#[derive(Serialize)]
struct Created {
    session: Uuid,
    token: String,
}

async fn create(State(app): State<App>) -> Response {
    let Some((session, token)) = app.sessions.add() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    tokio::spawn(app.sessions.hold(session, app.client));
    Json(Created { session, token }).into_response()
}

/// The current linking address, as text. 204 until Signal has given one.
async fn address(State(app): State<App>, Path(id): Path<Uuid>, headers: HeaderMap) -> Response {
    match app.sessions.with(id, &headers, |s| s.address.clone()) {
        Some(Some(address)) => address.into_response(),
        Some(None) => StatusCode::NO_CONTENT.into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Signal's encrypted reply, handed over once. The session ends with it.
async fn reply(State(app): State<App>, Path(id): Path<Uuid>, headers: HeaderMap) -> Response {
    match app.sessions.with(id, &headers, |s| {
        s.reply.as_ref().map(|(reply, _)| reply.clone())
    }) {
        Some(Some(reply)) => {
            app.sessions.lock().remove(&id);
            reply.into_response()
        }
        Some(None) => StatusCode::NO_CONTENT.into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    use super::*;

    async fn get_with(sessions: &Sessions, path: String, token: &str) -> (StatusCode, Vec<u8>) {
        let request = Request::get(path)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let response = router(sessions.clone()).oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        (status, body.to_vec())
    }

    #[tokio::test]
    async fn d008_the_reply_is_handed_over_once_to_the_holder_of_the_token() {
        let sessions = Sessions::default();
        let (id, token) = sessions.add().unwrap();
        let path = format!("/v1/sessions/{id}/reply");

        let (status, _) = get_with(&sessions, path.clone(), &token).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        sessions.receive(id, Event::Reply(b"first".to_vec()));
        sessions.receive(id, Event::Reply(b"second".to_vec()));

        let (status, _) = get_with(&sessions, path.clone(), "guess").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, body) = get_with(&sessions, path.clone(), &token).await;
        assert_eq!((status, body.as_slice()), (StatusCode::OK, &b"first"[..]));
        let (status, _) = get_with(&sessions, path, &token).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn d008_a_reply_is_let_go_after_the_hold() {
        let sessions = Sessions::default();
        let (id, token) = sessions.add().unwrap();
        let path = format!("/v1/sessions/{id}/reply");
        sessions.receive(id, Event::Reply(b"reply".to_vec()));

        // The reply arrived just inside the hold, then just outside it.
        let inside = Instant::now() - (HOLD - Duration::from_secs(5));
        sessions
            .lock()
            .get_mut(&id)
            .unwrap()
            .reply
            .as_mut()
            .unwrap()
            .1 = inside;
        let (status, _) = get_with(&sessions, path.clone(), &token).await;
        assert_eq!(status, StatusCode::OK);

        let (id, token) = sessions.add().unwrap();
        let path = format!("/v1/sessions/{id}/reply");
        sessions.receive(id, Event::Reply(b"reply".to_vec()));
        let outside = Instant::now() - (HOLD + Duration::from_secs(5));
        sessions
            .lock()
            .get_mut(&id)
            .unwrap()
            .reply
            .as_mut()
            .unwrap()
            .1 = outside;
        let (status, _) = get_with(&sessions, path, &token).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn d008_the_newest_address_is_given() {
        let sessions = Sessions::default();
        let (id, token) = sessions.add().unwrap();
        let path = format!("/v1/sessions/{id}/address");
        sessions.receive(id, Event::Address("one".into()));
        sessions.receive(id, Event::Address("two".into()));
        let (_, body) = get_with(&sessions, path, &token).await;
        assert_eq!(body, b"two");
    }
}
