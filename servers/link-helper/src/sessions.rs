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
    extract::{ConnectInfo, DefaultBodyLimit, Extension, Path, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    middleware,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::signal::{self, Event};

/// A session ends after this, or as soon as the reply is picked up.
const LIFETIME: Duration = Duration::from_secs(600);
/// A reply is held this long after it arrives. Signal stops accepting it after
/// somewhere between 300 and 600 seconds (decision 008).
const HOLD: Duration = Duration::from_secs(240);
/// A new code this often. The previous connection stays until Signal closes it.
const RENEW: Duration = Duration::from_secs(45);
/// How often a session that has its reply is looked at, to erase it in time.
const CHECK: Duration = Duration::from_secs(10);
/// Guards memory against a flood of sessions.
const MOST_SESSIONS: usize = 1000;

struct Session {
    /// What the page reads with.
    page_token: String,
    created: Instant,
    address: Option<String>,
    /// Flim's public key, sealed with the page's secret: the helper cannot read
    /// or change it.
    key: Option<String>,
    /// What Flim picks the reply up with, set when it gives its key.
    pickup_token: Option<String>,
    /// Signal's reply and when it arrived.
    reply: Option<(Vec<u8>, Instant)>,
    picked_up: bool,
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

    /// Adds a session and returns its id and the page's token.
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
                page_token: token.clone(),
                created: Instant::now(),
                address: None,
                key: None,
                pickup_token: None,
                reply: None,
                picked_up: false,
            },
        );
        Some((id, token))
    }

    fn bearer(headers: &HeaderMap) -> Option<&str> {
        headers
            .get(AUTHORIZATION)?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")
    }

    /// Runs `f` on a session whose page token matches. An unknown session and a
    /// wrong token look the same.
    fn for_page<T>(
        &self,
        id: Uuid,
        headers: &HeaderMap,
        f: impl FnOnce(&Session) -> T,
    ) -> Option<T> {
        self.drop_old();
        let token = Self::bearer(headers)?;
        self.lock()
            .get(&id)
            .filter(|session| session.page_token == token)
            .map(f)
    }

    fn waiting(&self, id: Uuid) -> bool {
        self.lock()
            .get(&id)
            .is_some_and(|s| s.reply.is_none() && !s.picked_up && s.created.elapsed() < LIFETIME)
    }

    fn receive(&self, id: Uuid, event: Event) {
        if let Some(session) = self.lock().get_mut(&id) {
            match event {
                Event::Address(address) => session.address = Some(address),
                // One reply per session.
                Event::Reply(_) if session.picked_up => {}
                Event::Reply(reply) => {
                    session.reply.get_or_insert((reply, Instant::now()));
                }
            }
        }
    }

    /// Holds linking connections for a session until it has its reply or ends.
    async fn hold(self, id: Uuid, client: reqwest::Client, url: Arc<str>) {
        while self.waiting(id) {
            let (sessions, client, url) = (self.clone(), client.clone(), url.clone());
            tokio::spawn(async move {
                // A failed connection is replaced by the next one.
                let _ = signal::listen(&client, &url, |event| sessions.receive(id, event)).await;
            });
            tokio::time::sleep(RENEW).await;
        }
        // Erased in time also when nobody asks for anything any more.
        while self.lock().contains_key(&id) {
            tokio::time::sleep(CHECK).await;
            self.drop_old();
        }
    }
}

#[derive(Clone)]
struct App {
    sessions: Sessions,
    client: reqwest::Client,
    limits: Arc<Limits>,
    /// Where Signal's linking connections go.
    signal_url: Arc<str>,
    /// Whether the source of a request is in `X-Forwarded-For` (decision 007).
    trust_proxy: bool,
}

/// What the helper is set up with.
pub struct Config {
    /// The page's origin, which the browser may use the helper from.
    pub allow_origin: String,
    pub trust_proxy: bool,
    pub per_source: usize,
    /// Signal's linking address, and a certificate authority for it besides
    /// Signal's own. Only a test sets these.
    pub signal_url: String,
    pub signal_extra_root: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            allow_origin: "https://flim.me".into(),
            trust_proxy: false,
            per_source: 20,
            signal_url: signal::URL.into(),
            signal_extra_root: None,
        }
    }
}

/// How many sessions a source may start in a minute. In memory only.
struct Limits {
    most: usize,
    seen: Mutex<HashMap<String, Vec<Instant>>>,
}

impl Limits {
    fn allow(&self, source: &str) -> bool {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let times = seen.entry(source.to_owned()).or_default();
        times.retain(|at| at.elapsed() < Duration::from_secs(60));
        times.push(Instant::now());
        let allowed = times.len() <= self.most;
        if seen.len() > 10_000 {
            seen.retain(|_, times| {
                times
                    .iter()
                    .any(|at| at.elapsed() < Duration::from_secs(60))
            });
        }
        allowed
    }
}

pub fn router_with(sessions: Sessions, config: Config) -> Router {
    Router::new()
        .route("/v1/sessions", post(create))
        .route("/v1/sessions/{id}/status", get(status))
        .route("/v1/sessions/{id}/key", put(give_key))
        .route("/v1/sessions/{id}/reply", get(reply))
        .layer(DefaultBodyLimit::max(2 * 1024))
        .layer(middleware::from_fn_with_state(
            config.allow_origin.clone(),
            allow_the_page,
        ))
        .with_state(App {
            sessions,
            client: signal::client(config.signal_extra_root.as_deref()),
            limits: Arc::new(Limits {
                most: config.per_source,
                seen: Mutex::default(),
            }),
            signal_url: config.signal_url.into(),
            trust_proxy: config.trust_proxy,
        })
}

/// Lets the page, and only the page, use the helper from a browser.
async fn allow_the_page(
    State(origin): State<String>,
    request: axum::extract::Request,
    next: middleware::Next,
) -> Response {
    let preflight = request.method() == axum::http::Method::OPTIONS;
    let mut response = if preflight {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    if let Ok(value) = origin.parse() {
        headers.insert("access-control-allow-origin", value);
    }
    headers.insert(
        "access-control-allow-headers",
        "authorization, content-type".parse().expect("header"),
    );
    headers.insert(
        "access-control-allow-methods",
        "GET, POST, OPTIONS".parse().expect("header"),
    );
    headers.insert("vary", "origin".parse().expect("header"));
    response
}

fn source_of(app: &App, headers: &HeaderMap, peer: Option<std::net::SocketAddr>) -> String {
    if app.trust_proxy
        && let Some(last) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.rsplit(',').next())
    {
        return last.trim().to_owned();
    }
    peer.map_or_else(String::new, |peer| peer.ip().to_string())
}

#[derive(Serialize)]
struct Created {
    session: Uuid,
    page_token: String,
}

async fn create(
    State(app): State<App>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<std::net::SocketAddr>>>,
) -> Response {
    let source = source_of(
        &app,
        &headers,
        peer.map(|Extension(ConnectInfo(peer))| peer),
    );
    if !app.limits.allow(&source) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Some((session, page_token)) = app.sessions.add() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    tokio::spawn(app.sessions.hold(session, app.client, app.signal_url));
    Json(Created {
        session,
        page_token,
    })
    .into_response()
}

#[derive(Serialize)]
struct Status {
    /// `waiting_for_flim`, `waiting_for_signal` or `done`.
    state: &'static str,
    /// The newest linking address from Signal, once there is one.
    address: Option<String>,
    /// Flim's sealed public key, once it has given it.
    key: Option<String>,
}

async fn status(State(app): State<App>, Path(id): Path<Uuid>, headers: HeaderMap) -> Response {
    match app.sessions.for_page(id, &headers, |s| Status {
        state: if s.reply.is_some() || s.picked_up {
            "done"
        } else if s.key.is_some() {
            "waiting_for_signal"
        } else {
            "waiting_for_flim"
        },
        address: s.address.clone(),
        key: s.key.clone(),
    }) {
        Some(status) => Json(status).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct Key {
    key: String,
    pickup_token: String,
}

/// Flim gives its sealed public key and the token it will pick the reply up
/// with. One Flim for each session: the first to give a key keeps it.
async fn give_key(State(app): State<App>, Path(id): Path<Uuid>, Json(body): Json<Key>) -> Response {
    app.sessions.drop_old();
    if body.key.len() > 512 || !(16..=128).contains(&body.pickup_token.len()) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match app.sessions.lock().get_mut(&id) {
        None => StatusCode::NOT_FOUND.into_response(),
        Some(session) if session.key.is_some() => StatusCode::CONFLICT.into_response(),
        Some(session) => {
            session.key = Some(body.key);
            session.pickup_token = Some(body.pickup_token);
            StatusCode::NO_CONTENT.into_response()
        }
    }
}

/// Signal's encrypted reply, handed over once to the holder of the pick-up
/// token, and erased at once.
async fn reply(State(app): State<App>, Path(id): Path<Uuid>, headers: HeaderMap) -> Response {
    app.sessions.drop_old();
    let Some(token) = Sessions::bearer(&headers) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut sessions = app.sessions.lock();
    let Some(session) = sessions.get_mut(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if session.pickup_token.as_deref() != Some(token) || session.picked_up {
        return StatusCode::NOT_FOUND.into_response();
    }
    match session.reply.take() {
        Some((reply, _)) => {
            session.picked_up = true;
            reply.into_response()
        }
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    use super::*;

    async fn call(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
        let response = app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        (status, body.to_vec())
    }

    async fn get_with(sessions: &Sessions, path: String, token: &str) -> (StatusCode, Vec<u8>) {
        let request = Request::get(path)
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        call(&router_with(sessions.clone(), Config::default()), request).await
    }

    async fn put_key(sessions: &Sessions, id: Uuid, key: &str, token: &str) -> StatusCode {
        let request = Request::put(format!("/v1/sessions/{id}/key"))
            .header("content-type", "application/json")
            .body(Body::from(
                serde_json::json!({"key": key, "pickup_token": token}).to_string(),
            ))
            .unwrap();
        call(&router_with(sessions.clone(), Config::default()), request)
            .await
            .0
    }

    /// A session as the page makes it, and Flim's key given with `pickup`.
    async fn paired(sessions: &Sessions) -> (Uuid, String, &'static str) {
        let (id, page_token) = sessions.add().unwrap();
        let pickup = "pickup-token-0123456789";
        assert_eq!(
            put_key(sessions, id, "sealed", pickup).await,
            StatusCode::NO_CONTENT
        );
        (id, page_token, pickup)
    }

    #[tokio::test]
    async fn d008_the_reply_is_handed_over_once_to_flim_and_not_to_the_page() {
        let sessions = Sessions::default();
        let (id, page_token, pickup) = paired(&sessions).await;
        let path = format!("/v1/sessions/{id}/reply");

        let (status, _) = get_with(&sessions, path.clone(), pickup).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        sessions.receive(id, Event::Reply(b"first".to_vec()));
        sessions.receive(id, Event::Reply(b"second".to_vec()));

        // Neither a guess nor the page's own token gets it.
        for wrong in ["guess", page_token.as_str()] {
            let (status, _) = get_with(&sessions, path.clone(), wrong).await;
            assert_eq!(status, StatusCode::NOT_FOUND);
        }
        let (status, body) = get_with(&sessions, path.clone(), pickup).await;
        assert_eq!((status, body.as_slice()), (StatusCode::OK, &b"first"[..]));
        let (status, _) = get_with(&sessions, path, pickup).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        // Nor is a later one kept.
        sessions.receive(id, Event::Reply(b"third".to_vec()));
        // The reply is gone, and the page can still see that linking is done.
        assert!(sessions.lock().get(&id).unwrap().reply.is_none());
        let (_, body) = get_with(&sessions, format!("/v1/sessions/{id}/status"), &page_token).await;
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["state"],
            "done"
        );
    }

    #[tokio::test]
    async fn d008_a_reply_is_let_go_after_the_hold() {
        let sessions = Sessions::default();
        let (id, _, pickup) = paired(&sessions).await;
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
        let (status, _) = get_with(&sessions, path.clone(), pickup).await;
        assert_eq!(status, StatusCode::OK);

        let (id, _, pickup) = paired(&sessions).await;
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
        let (status, _) = get_with(&sessions, path, pickup).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn d008_the_page_sees_the_newest_address_and_each_step() {
        let sessions = Sessions::default();
        let (id, page_token) = sessions.add().unwrap();
        let path = format!("/v1/sessions/{id}/status");
        let state = |body: Vec<u8>| serde_json::from_slice::<serde_json::Value>(&body).unwrap();

        let (_, body) = get_with(&sessions, path.clone(), &page_token).await;
        assert_eq!(state(body)["state"], "waiting_for_flim");
        sessions.receive(id, Event::Address("one".into()));
        sessions.receive(id, Event::Address("two".into()));
        assert_eq!(
            put_key(&sessions, id, "sealed", "pickup-token-0123456789").await,
            StatusCode::NO_CONTENT
        );
        let (_, body) = get_with(&sessions, path.clone(), &page_token).await;
        let seen = state(body);
        assert_eq!(
            (
                seen["state"].as_str(),
                seen["address"].as_str(),
                seen["key"].as_str()
            ),
            (Some("waiting_for_signal"), Some("two"), Some("sealed"))
        );
        sessions.receive(id, Event::Reply(b"reply".to_vec()));
        let (_, body) = get_with(&sessions, path.clone(), &page_token).await;
        assert_eq!(state(body)["state"], "done");
        // Not for anyone else.
        let (status, _) = get_with(&sessions, path, "guess").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn d008_only_one_flim_can_give_its_key_and_what_it_gives_is_checked() {
        let sessions = Sessions::default();
        let (id, _) = sessions.add().unwrap();
        assert_eq!(
            put_key(&sessions, id, &"x".repeat(600), "pickup-token-0123456789").await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            put_key(&sessions, id, "sealed", "short").await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            put_key(&sessions, id, "first", "pickup-token-0123456789").await,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            put_key(&sessions, id, "second", "other-token-0123456789").await,
            StatusCode::CONFLICT
        );
        assert_eq!(
            sessions.lock().get(&id).unwrap().key.as_deref(),
            Some("first")
        );
        assert_eq!(
            put_key(
                &sessions,
                Uuid::new_v4(),
                "sealed",
                "pickup-token-0123456789"
            )
            .await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn d008_a_source_can_start_only_so_many_sessions_and_only_the_page_may_use_the_helper() {
        let sessions = Sessions::default();
        // A Signal that is not there, so that no test reaches the real one.
        let app = router_with(
            sessions,
            Config {
                per_source: 3,
                signal_url: "wss://127.0.0.1:1/".into(),
                ..Config::default()
            },
        );
        let mut statuses = Vec::new();
        for _ in 0..5 {
            let (status, _) = call(
                &app,
                Request::post("/v1/sessions").body(Body::empty()).unwrap(),
            )
            .await;
            statuses.push(status);
        }
        assert_eq!(&statuses[..3], &[StatusCode::OK; 3]);
        assert_eq!(&statuses[3..], &[StatusCode::TOO_MANY_REQUESTS; 2]);
        let preflight = Request::options("/v1/sessions")
            .body(Body::empty())
            .unwrap();
        let response = app.clone().oneshot(preflight).await.unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            response.headers()["access-control-allow-origin"],
            "https://flim.me"
        );
    }
}
