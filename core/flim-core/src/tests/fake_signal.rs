// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The core fetching from a fake Signal server (decision 002), also across
//! processes that are stopped or run side by side.

use std::time::Duration;

use fake_signal::FakeSignal;
use prost::Message;
use tokio::time::Instant;

use super::{Pair, pair};
use crate::{
    client::Client,
    receive::{Limits, fetch},
};

fn limits(seconds: u64) -> Limits {
    Limits {
        deadline: Instant::now() + Duration::from_secs(seconds),
        linger: Duration::ZERO,
    }
}

/// Makes the pair's device talk to the fake server.
fn connect(pair: &mut Pair, server: &FakeSignal) {
    pair.client = Client::open_for_test(
        pair.db().clone(),
        server.url(),
        server.certificate_authority(),
    )
    .unwrap();
}

async fn queue(pair: &mut Pair, server: &FakeSignal, texts: &[&str]) {
    for text in texts {
        let envelope = pair.text(text, None).await;
        server.queue(envelope.encode_to_vec());
    }
}

#[tokio::test]
async fn d002_fetching_stores_every_message_and_then_acknowledges_it() {
    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    connect(&mut pair, &server);
    queue(&mut pair, &server, &["one", "two", "three"]).await;

    let report = fetch(&mut pair.client, limits(20), |_| {}).await.unwrap();

    assert_eq!(report.envelopes, 3);
    assert!(report.queue_emptied);
    let mut bodies = pair.bodies();
    bodies.sort();
    assert_eq!(bodies, ["one", "three", "two"]);
    assert_eq!(server.queued(), 0);
}

#[tokio::test]
async fn d002_an_envelope_that_cannot_be_stored_stays_with_signal_until_it_can() {
    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    connect(&mut pair, &server);
    queue(&mut pair, &server, &["kept"]).await;
    pair.db()
        .run(|c| {
            c.execute_batch(
                "CREATE TRIGGER full BEFORE INSERT ON messages
                 BEGIN SELECT RAISE(ABORT, 'disk full'); END",
            )
        })
        .unwrap();

    assert!(fetch(&mut pair.client, limits(20), |_| {}).await.is_err());
    assert_eq!(server.queued(), 1, "Signal must keep what was not stored");
    assert!(pair.bodies_all().is_empty());

    pair.db()
        .run(|c| c.execute_batch("DROP TRIGGER full"))
        .unwrap();
    connect(&mut pair, &server);
    let report = fetch(&mut pair.client, limits(20), |_| {}).await.unwrap();
    assert_eq!(report.new_messages.len(), 1);
    assert_eq!(pair.bodies_all(), ["kept"]);
    assert_eq!(server.queued(), 0);
}

// --- Several processes ------------------------------------------------------

const DIRECTORY: &str = "FLIM_TEST_DIRECTORY";
const KEY: &str = "FLIM_TEST_KEY";
const URL: &str = "FLIM_TEST_URL";
const AUTHORITY: &str = "FLIM_TEST_AUTHORITY";
/// Exit code of a child that found another process fetching.
const BUSY: i32 = 3;

/// The other process of the tests below: the same test binary, started again.
/// It does nothing in a normal run. It fetches the way the apps do, under the
/// fetch lock, and ends when the queue has been empty for a moment.
#[tokio::test]
async fn child_fetches_under_the_lock() {
    let Ok(directory) = std::env::var(DIRECTORY) else {
        return;
    };
    let directory = std::path::PathBuf::from(directory);
    let key =
        crate::db::DbKey::from_bytes(&hex::decode(std::env::var(KEY).unwrap()).unwrap()).unwrap();
    let db = crate::db::Db::open(&directory.join("flim.sqlite"), &key).unwrap();
    let url = std::env::var(URL).unwrap().parse().unwrap();
    let mut client = Client::open_for_test(db, url, std::env::var(AUTHORITY).unwrap()).unwrap();

    let _lock = match crate::lock::FetchLock::acquire(&directory) {
        Ok(lock) => lock,
        Err(crate::Error::Busy) => std::process::exit(BUSY),
        Err(error) => panic!("{error}"),
    };
    let limits = Limits {
        deadline: Instant::now() + Duration::from_secs(60),
        linger: Duration::from_millis(300),
    };
    fetch(&mut client, limits, |_| {}).await.unwrap();
}

fn start_child(pair: &Pair, server: &FakeSignal) -> std::process::Child {
    std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "tests::fake_signal::child_fetches_under_the_lock",
            "--test-threads=1",
        ])
        .env(DIRECTORY, pair.directory.path())
        .env(KEY, hex::encode(pair.key.as_bytes()))
        .env(URL, server.url().as_str())
        .env(AUTHORITY, server.certificate_authority())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

/// Waits until the server holds at most `left` envelopes.
async fn until_queued_at_most(server: &FakeSignal, left: usize) {
    let started = Instant::now();
    while server.queued() > left {
        assert!(started.elapsed() < Duration::from_secs(30), "no progress");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

const TEXTS: [&str; 30] = [
    "m00", "m01", "m02", "m03", "m04", "m05", "m06", "m07", "m08", "m09", "m10", "m11", "m12",
    "m13", "m14", "m15", "m16", "m17", "m18", "m19", "m20", "m21", "m22", "m23", "m24", "m25",
    "m26", "m27", "m28", "m29",
];

// Several threads: the test waits for other processes, and the server must go on.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d002_a_process_stopped_mid_fetch_loses_nothing_and_frees_the_lock() {
    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    queue(&mut pair, &server, &TEXTS[..20]).await;
    server.set_delay(Duration::from_millis(100));

    let mut child = start_child(&pair, &server);
    until_queued_at_most(&server, 17).await;
    assert!(
        child.try_wait().unwrap().is_none(),
        "ended before it was stopped"
    );
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(
        server.queued() > 0,
        "everything was fetched before the stop"
    );

    // The system released the dead process's lock.
    drop(crate::lock::FetchLock::acquire(pair.directory.path()).unwrap());

    server.set_delay(Duration::ZERO);
    connect(&mut pair, &server);
    fetch(&mut pair.client, limits(20), |_| {}).await.unwrap();

    let mut bodies = pair.bodies_all();
    bodies.sort();
    assert_eq!(bodies, TEXTS[..20], "each message stored exactly once");
    assert_eq!(server.queued(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d002_only_one_process_fetches_at_a_time() {
    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    queue(&mut pair, &server, &TEXTS[..10]).await;
    server.set_delay(Duration::from_millis(60));

    let mut first = start_child(&pair, &server);
    until_queued_at_most(&server, 8).await;

    // Both the lock and a second process say the first is fetching.
    assert!(matches!(
        crate::lock::FetchLock::acquire(pair.directory.path()),
        Err(crate::Error::Busy)
    ));
    let second = start_child(&pair, &server).wait().unwrap();
    assert_eq!(second.code(), Some(BUSY));

    assert!(first.wait().unwrap().success());
    assert_eq!(server.queued(), 0);
    drop(crate::lock::FetchLock::acquire(pair.directory.path()).unwrap());
    connect(&mut pair, &server);
    let mut bodies = pair.bodies_all();
    bodies.sort();
    assert_eq!(bodies, TEXTS[..10]);
}

#[tokio::test]
async fn d003_a_refusal_by_signal_is_told_apart_from_a_fault_on_its_side() {
    use crate::Problem;

    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    let cases = [
        (401, Problem::Unlinked),
        (499, Problem::UpdateRequired),
        (403, Problem::Unreachable),
        (429, Problem::Unreachable),
        (500, Problem::Unreachable),
        (503, Problem::Unreachable),
    ];
    for (status, expected) in cases {
        server.refuse_with(Some(status));
        connect(&mut pair, &server);
        let error = fetch(&mut pair.client, limits(5), |_| {})
            .await
            .err()
            .unwrap();
        assert_eq!(error.problem(), Some(expected), "status {status}");
    }

    // Nobody answers at all.
    drop(server);
    let error = fetch(&mut pair.client, limits(5), |_| {})
        .await
        .err()
        .unwrap();
    assert_eq!(error.problem(), Some(Problem::Unreachable));
}

#[test]
fn d003_failures_that_are_not_about_signal_are_not_problems() {
    assert_eq!(crate::Error::UnknownChat.problem(), None);
    assert_eq!(crate::Error::NotLinked.problem(), None);
}
