// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Decision 022, against a real PostgreSQL that the test starts for itself.
//! Apple and Google are faked.

use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use http_body_util::BodyExt;
use relay::{
    Relay,
    limits::Limits,
    push::{Outcome, Pusher, Service},
    router,
    store::{Store, hash},
};
use tower::ServiceExt;

/// A PostgreSQL server of its own in a temporary folder, stopped at the end.
struct Postgres {
    directory: tempfile::TempDir,
    child: Child,
}

fn binary(name: &str) -> PathBuf {
    for folder in [
        "/usr/lib/postgresql/18/bin",
        "/usr/lib/postgresql/17/bin",
        "/usr/lib/postgresql/16/bin",
    ] {
        let path = PathBuf::from(folder).join(name);
        if path.exists() {
            return path;
        }
    }
    PathBuf::from(name)
}

impl Postgres {
    fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let data = directory.path().join("data");
        let run = Command::new(binary("initdb"))
            .args(["-D"])
            .arg(&data)
            .args(["-A", "trust", "-U", "relay"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(run.success());
        let child = Command::new(binary("postgres"))
            .arg("-D")
            .arg(&data)
            .arg("-k")
            .arg(directory.path())
            .args(["-c", "listen_addresses="])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let server = Self { directory, child };
        for _ in 0..100 {
            let ready = Command::new(binary("pg_isready"))
                .arg("-h")
                .arg(server.directory.path())
                .stdout(Stdio::null())
                .status()
                .unwrap();
            if ready.success() {
                return server;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("PostgreSQL did not start");
    }

    fn pool(&self) -> deadpool_postgres::Pool {
        let mut config = tokio_postgres::Config::new();
        config.host_path(self.directory.path());
        config.user("relay");
        config.dbname("postgres");
        let manager = deadpool_postgres::Manager::new(config, tokio_postgres::NoTls);
        deadpool_postgres::Pool::builder(manager)
            .max_size(4)
            .build()
            .unwrap()
    }
}

impl Drop for Postgres {
    fn drop(&mut self) {
        // Asked to stop, not killed: a killed one leaves its shared memory behind,
        // which fills /dev/shm after some runs.
        let _ = Command::new("kill")
            .args(["-INT", &self.child.id().to_string()])
            .status();
        let _ = self.child.wait();
    }
}

/// Apple and Google, pretending. It records what it was asked to send.
#[derive(Default)]
struct Fake {
    sent: Mutex<Vec<(Service, String)>>,
    answers: Mutex<HashMap<String, Outcome>>,
}

#[async_trait]
impl Pusher for Fake {
    async fn push(&self, service: Service, address: &str) -> Outcome {
        self.sent
            .lock()
            .unwrap()
            .push((service, address.to_owned()));
        self.answers
            .lock()
            .unwrap()
            .get(address)
            .copied()
            .unwrap_or(Outcome::Sent)
    }
}

struct Setup {
    _postgres: Postgres,
    app: Router,
    relay: Arc<Relay>,
    fake: Arc<Fake>,
}

async fn setup_with(limits: Limits) -> Setup {
    let postgres = Postgres::start();
    let store = Store::new(postgres.pool()).await.unwrap();
    let fake = Arc::new(Fake::default());
    let relay = Relay::new(store, fake.clone(), limits, false);
    Setup {
        app: router(relay.clone()),
        relay,
        fake,
        _postgres: postgres,
    }
}

async fn setup() -> Setup {
    setup_with(Limits::standard()).await
}

impl Setup {
    async fn call(
        &self,
        method: &str,
        path: &str,
        credential: Option<&str>,
        body: serde_json::Value,
    ) -> (StatusCode, String) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if let Some(credential) = credential {
            request = request.header("authorization", format!("Bearer {credential}"));
        }
        let response = self
            .app
            .clone()
            .oneshot(request.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    async fn register(&self, address: &str, service: &str) -> String {
        let (status, body) = self
            .call(
                "POST",
                "/v1/registrations",
                None,
                serde_json::json!({"push_address": address, "service": service}),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        serde_json::from_str::<serde_json::Value>(&body).unwrap()["credential"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn add_token(&self, credential: &str, token: &[u8], start_at: Option<i64>) -> StatusCode {
        let hash = URL_SAFE_NO_PAD.encode(hash(token));
        let body = start_at.map_or(
            serde_json::json!({}),
            |at| serde_json::json!({"start_at": at}),
        );
        self.call("PUT", &format!("/v1/tokens/{hash}"), Some(credential), body)
            .await
            .0
    }

    async fn ring(&self, token: &[u8]) -> (StatusCode, String) {
        let reply = self
            .call(
                "POST",
                "/v1/ring",
                None,
                serde_json::json!({"token": URL_SAFE_NO_PAD.encode(token)}),
            )
            .await;
        self.relay.settle().await;
        reply
    }

    fn sent(&self) -> Vec<(Service, String)> {
        self.fake.sent.lock().unwrap().clone()
    }
}

const TOKEN: [u8; 32] = [7; 32];

#[tokio::test]
async fn d022_a_ring_reaches_the_address_of_the_token_with_the_right_push_service() {
    let setup = setup().await;
    let sandbox = setup.register("aaaa", "apns_sandbox").await;
    let android = setup.register("bbbb", "fcm").await;
    assert_eq!(
        setup.add_token(&sandbox, &TOKEN, None).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        setup.add_token(&android, &[8; 32], None).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(setup.ring(&TOKEN).await.0, StatusCode::ACCEPTED);
    assert_eq!(setup.ring(&[8; 32]).await.0, StatusCode::ACCEPTED);
    assert_eq!(
        setup.sent(),
        [
            (Service::ApnsSandbox, "aaaa".to_owned()),
            (Service::Fcm, "bbbb".to_owned())
        ]
    );
}

#[tokio::test]
async fn d022_the_sender_cannot_tell_a_known_token_from_an_unknown_removed_or_waiting_one() {
    let setup = setup().await;
    let credential = setup.register("aaaa", "apns").await;
    setup.add_token(&credential, &TOKEN, None).await;
    setup
        .add_token(&credential, &[2; 32], Some(i64::MAX / 2))
        .await;
    setup.add_token(&credential, &[3; 32], None).await;
    let hash3 = URL_SAFE_NO_PAD.encode(hash(&[3; 32]));
    setup
        .call(
            "DELETE",
            &format!("/v1/tokens/{hash3}"),
            Some(&credential),
            serde_json::json!({}),
        )
        .await;

    let known = setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().len(), 1);
    for token in [vec![9_u8; 32], vec![2; 32], vec![3; 32], vec![1; 3]] {
        assert_eq!(setup.ring(&token).await, known, "token {token:?}");
    }
    // A ring that is not even understood gets the same answer.
    let (status, body) = setup
        .call("POST", "/v1/ring", None, serde_json::json!({"nonsense": 1}))
        .await;
    assert_eq!((status, body), known);
    assert_eq!(setup.sent().len(), 1);
}

#[tokio::test]
async fn d022_a_token_with_a_start_time_rings_only_after_it() {
    let setup = setup().await;
    let credential = setup.register("aaaa", "apns").await;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    setup
        .add_token(&credential, &TOKEN, Some(now + 60 * 60 * 1000))
        .await;
    setup.ring(&TOKEN).await;
    assert!(setup.sent().is_empty());
    // The same token registered again without a time works at once (unmute).
    setup.add_token(&credential, &TOKEN, None).await;
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().len(), 1);
    // And a mute removes it.
    let hash = URL_SAFE_NO_PAD.encode(hash(&TOKEN));
    setup
        .call(
            "DELETE",
            &format!("/v1/tokens/{hash}"),
            Some(&credential),
            serde_json::json!({}),
        )
        .await;
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().len(), 1);
}

#[tokio::test]
async fn d022_a_token_can_ring_only_a_few_times_a_minute() {
    let setup = setup_with(Limits::new(Duration::from_secs(60), 3, 100)).await;
    let credential = setup.register("aaaa", "apns").await;
    setup.add_token(&credential, &TOKEN, None).await;
    for _ in 0..8 {
        assert_eq!(setup.ring(&TOKEN).await.0, StatusCode::ACCEPTED);
    }
    assert_eq!(setup.sent().len(), 3);
}

#[tokio::test]
async fn d022_one_source_can_ring_only_so_much() {
    let setup = setup_with(Limits::new(Duration::from_secs(60), 100, 4)).await;
    let credential = setup.register("aaaa", "apns").await;
    for number in 0..6_u8 {
        setup.add_token(&credential, &[number + 20; 32], None).await;
    }
    for number in 0..6_u8 {
        setup.ring(&[number + 20; 32]).await;
    }
    assert_eq!(setup.sent().len(), 4);
}

#[tokio::test]
async fn d022_an_address_that_apple_or_google_refuse_is_erased_with_its_tokens() {
    let setup = setup().await;
    let credential = setup.register("dead", "apns").await;
    setup.add_token(&credential, &TOKEN, None).await;
    setup.add_token(&credential, &[4; 32], None).await;
    setup
        .fake
        .answers
        .lock()
        .unwrap()
        .insert("dead".into(), Outcome::Gone);
    setup.ring(&TOKEN).await;
    // Nothing is left: not for this token, not for the other, not the credential.
    setup.ring(&[4; 32]).await;
    assert_eq!(setup.sent().len(), 1);
    let (status, _) = setup
        .call(
            "PUT",
            "/v1/registrations/address",
            Some(&credential),
            serde_json::json!({"push_address": "new", "service": "apns"}),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // The app registers again with the same tokens (decision 022).
    let again = setup.register("new", "apns").await;
    assert_eq!(
        setup.add_token(&again, &TOKEN, None).await,
        StatusCode::NO_CONTENT
    );
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().last().unwrap().1, "new");
}

#[tokio::test]
async fn d022_a_failed_push_keeps_the_registration_and_is_not_tried_again() {
    let setup = setup().await;
    let credential = setup.register("flaky", "fcm").await;
    setup.add_token(&credential, &TOKEN, None).await;
    setup
        .fake
        .answers
        .lock()
        .unwrap()
        .insert("flaky".into(), Outcome::Failed);
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().len(), 1);
    setup.fake.answers.lock().unwrap().clear();
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().len(), 2);
}

#[tokio::test]
async fn d022_a_new_push_address_and_unregistering_take_effect() {
    let setup = setup().await;
    let credential = setup.register("old", "apns").await;
    setup.add_token(&credential, &TOKEN, None).await;
    let (status, _) = setup
        .call(
            "PUT",
            "/v1/registrations/address",
            Some(&credential),
            serde_json::json!({"push_address": "fresh", "service": "apns_sandbox"}),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent(), [(Service::ApnsSandbox, "fresh".to_owned())]);
    let (status, _) = setup
        .call(
            "DELETE",
            "/v1/registrations",
            Some(&credential),
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent().len(), 1);
}

#[tokio::test]
async fn d022_nobody_can_take_over_or_remove_the_token_of_another_registration() {
    let setup = setup().await;
    let mine = setup.register("mine", "apns").await;
    let thief = setup.register("thief", "apns").await;
    setup.add_token(&mine, &TOKEN, None).await;
    assert_eq!(
        setup.add_token(&thief, &TOKEN, None).await,
        StatusCode::CONFLICT
    );
    let hash = URL_SAFE_NO_PAD.encode(hash(&TOKEN));
    setup
        .call(
            "DELETE",
            &format!("/v1/tokens/{hash}"),
            Some(&thief),
            serde_json::json!({}),
        )
        .await;
    setup.ring(&TOKEN).await;
    assert_eq!(setup.sent(), [(Service::Apns, "mine".to_owned())]);
}

#[tokio::test]
async fn d022_requests_without_a_known_credential_or_with_bad_content_are_refused() {
    let setup = setup().await;
    let bad = |body| setup.call("POST", "/v1/registrations", None, body);
    assert_eq!(
        bad(serde_json::json!({"push_address": "x", "service": "sms"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        bad(serde_json::json!({"push_address": "", "service": "fcm"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        bad(serde_json::json!({"push_address": "../a?b", "service": "apns"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        bad(serde_json::json!({"push_address": "a b", "service": "fcm"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    let hash = URL_SAFE_NO_PAD.encode(hash(&TOKEN));
    for credential in [None, Some("AAAA"), Some("not base64!")] {
        let (status, _) = setup
            .call(
                "PUT",
                &format!("/v1/tokens/{hash}"),
                credential,
                serde_json::json!({}),
            )
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let credential = setup.register("aaaa", "apns").await;
    let (status, _) = setup
        .call(
            "PUT",
            "/v1/tokens/short",
            Some(&credential),
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // A large body is refused before it is read.
    let big = "x".repeat(10_000);
    assert_eq!(
        bad(serde_json::json!({"push_address": big, "service": "fcm"}))
            .await
            .0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
}

#[tokio::test]
async fn d022_the_stored_data_has_no_record_of_who_rang_whom_or_when() {
    let setup = setup().await;
    let credential = setup.register("aaaa", "apns").await;
    setup.add_token(&credential, &TOKEN, None).await;
    for _ in 0..3 {
        setup.ring(&TOKEN).await;
    }
    let pool = setup._postgres.pool();
    let client = pool.get().await.unwrap();
    // Which tables there are, and that no column holds a time or an address
    // of the sender.
    let tables: Vec<String> = client
        .query("SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' ORDER BY 1", &[])
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    assert_eq!(tables, ["registrations", "tokens", "totals"]);
    let timey: Vec<String> = client
        .query(
            "SELECT column_name FROM information_schema.columns WHERE table_schema = 'public'
             AND (data_type LIKE 'timestamp%' OR data_type IN ('inet', 'cidr', 'interval', 'date', 'time without time zone'))",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    assert!(timey.is_empty(), "{timey:?}");
    // The only start time is the one the owner chose for a mute; here: none.
    let starts: Vec<i64> = client
        .query("SELECT start_at FROM tokens", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(starts, [0]);
    // Only totals for the whole service.
    let totals = setup.relay.store().totals().await.unwrap();
    assert_eq!(
        totals,
        [("registrations".to_owned(), 1), ("rings".to_owned(), 3)]
    );
    // The token itself is not stored, only its hash.
    let stored: Vec<Vec<u8>> = client
        .query("SELECT hash FROM tokens", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(stored, [hash(&TOKEN)]);
    assert_ne!(stored[0], TOKEN.to_vec());
}
