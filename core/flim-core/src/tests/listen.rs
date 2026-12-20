// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Staying connected to Signal while the app is open (decision 035).

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use fake_signal::FakeSignal;
use prost::Message;
use tokio::time::Instant;

use super::{Pair, pair};
use crate::{
    Error, Problem,
    ffi::{Core, LinkState},
    receive::ListenObserver,
};

#[derive(Default)]
struct Heard {
    changes: AtomicU32,
    up: Mutex<Option<bool>>,
    ended: Mutex<Option<Problem>>,
}

struct Observer(Arc<Heard>);

impl ListenObserver for Observer {
    fn changed(&self) {
        self.0.changes.fetch_add(1, Ordering::SeqCst);
    }
    fn connection(&self, connected: bool) {
        *self.0.up.lock().unwrap() = Some(connected);
    }
    fn ended(&self, problem: Problem) {
        *self.0.ended.lock().unwrap() = Some(problem);
    }
}

fn core_for(pair: &Pair, server: &FakeSignal) -> Arc<Core> {
    let core = Core::new(
        pair.directory.path().to_str().unwrap().to_owned(),
        pair.key.as_bytes().to_vec(),
    )
    .unwrap();
    *core.test_server.lock().unwrap() = Some((server.url(), server.certificate_authority()));
    core
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "waited for {what}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn send(pair: &mut Pair, server: &FakeSignal, text: &str) {
    let envelope = pair.text(text, None).await;
    server.queue(envelope.encode_to_vec());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d035_a_message_that_arrives_while_listening_is_stored_acknowledged_and_told() {
    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    let core = core_for(&pair, &server);
    let heard = Arc::new(Heard::default());
    let listener = core
        .clone()
        .listen(Box::new(Observer(heard.clone())))
        .unwrap();
    until("the connection", || *heard.up.lock().unwrap() == Some(true)).await;

    send(&mut pair, &server, "first").await;
    until("the message", || heard.changes.load(Ordering::SeqCst) > 0).await;
    send(&mut pair, &server, "second").await;
    until("the next", || pair.bodies_all().len() == 2).await;

    assert_eq!(server.queued(), 0, "stored messages are acknowledged");
    let mut bodies = pair.bodies_all();
    bodies.sort();
    assert_eq!(bodies, ["first", "second"]);
    listener.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d035_a_lost_connection_is_made_again_and_nothing_is_missed() {
    let server = FakeSignal::start().await;
    let mut pair = pair().await;
    let core = core_for(&pair, &server);
    let heard = Arc::new(Heard::default());
    let listener = core
        .clone()
        .listen(Box::new(Observer(heard.clone())))
        .unwrap();
    until("the connection", || *heard.up.lock().unwrap() == Some(true)).await;

    server.drop_connections();
    until("the loss", || *heard.up.lock().unwrap() == Some(false)).await;
    send(&mut pair, &server, "while away").await;
    until("the new connection", || {
        *heard.up.lock().unwrap() == Some(true) && pair.bodies_all().len() == 1
    })
    .await;

    assert_eq!(server.queued(), 0);
    listener.stop();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d035_stopping_is_prompt_and_lets_the_lock_go() {
    let server = FakeSignal::start().await;
    let pair = pair().await;
    let core = core_for(&pair, &server);
    let heard = Arc::new(Heard::default());
    let listener = core
        .clone()
        .listen(Box::new(Observer(heard.clone())))
        .unwrap();
    until("the connection", || *heard.up.lock().unwrap() == Some(true)).await;

    // Others do not fetch while the app listens, and the app does not listen twice.
    assert!(matches!(core.fetch(true, 1, 0), Err(Error::Busy)));
    assert!(matches!(
        core.clone().listen(Box::new(Observer(heard.clone()))),
        Err(Error::Busy)
    ));

    let started = Instant::now();
    tokio::task::spawn_blocking(move || listener.stop())
        .await
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(*heard.up.lock().unwrap(), Some(false));
    assert!(
        heard.ended.lock().unwrap().is_none(),
        "stopping is not an ending"
    );
    drop(crate::lock::FetchLock::acquire(pair.directory.path()).unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d035_letting_go_of_the_listener_stops_it() {
    let server = FakeSignal::start().await;
    let pair = pair().await;
    let core = core_for(&pair, &server);
    let heard = Arc::new(Heard::default());
    let listener = core
        .clone()
        .listen(Box::new(Observer(heard.clone())))
        .unwrap();
    until("the connection", || *heard.up.lock().unwrap() == Some(true)).await;

    tokio::task::spawn_blocking(move || drop(listener))
        .await
        .unwrap();
    drop(crate::lock::FetchLock::acquire(pair.directory.path()).unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d035_a_device_signal_no_longer_knows_ends_the_listening() {
    let server = FakeSignal::start().await;
    let pair = pair().await;
    let core = core_for(&pair, &server);
    let heard = Arc::new(Heard::default());
    let listener = core
        .clone()
        .listen(Box::new(Observer(heard.clone())))
        .unwrap();
    until("the connection", || *heard.up.lock().unwrap() == Some(true)).await;

    server.refuse_with(Some(401));
    server.drop_connections();
    until("the end", || heard.ended.lock().unwrap().is_some()).await;

    assert_eq!(*heard.ended.lock().unwrap(), Some(Problem::Unlinked));
    assert_eq!(core.link_state().unwrap(), LinkState::Unlinked);
    listener.stop();
    drop(crate::lock::FetchLock::acquire(pair.directory.path()).unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn d035_a_version_signal_refuses_ends_it_and_other_faults_are_tried_again() {
    let server = FakeSignal::start().await;
    let pair = pair().await;
    let core = core_for(&pair, &server);
    let heard = Arc::new(Heard::default());
    let listener = core
        .clone()
        .listen(Box::new(Observer(heard.clone())))
        .unwrap();
    until("the connection", || *heard.up.lock().unwrap() == Some(true)).await;

    server.refuse_with(Some(503));
    server.drop_connections();
    until("the loss", || *heard.up.lock().unwrap() == Some(false)).await;
    assert!(heard.ended.lock().unwrap().is_none());
    server.refuse_with(None);
    until("the new connection", || {
        *heard.up.lock().unwrap() == Some(true)
    })
    .await;

    server.refuse_with(Some(499));
    server.drop_connections();
    until("the end", || heard.ended.lock().unwrap().is_some()).await;
    assert_eq!(*heard.ended.lock().unwrap(), Some(Problem::UpdateRequired));
    assert_eq!(core.link_state().unwrap(), LinkState::Linked);
    listener.stop();
}
