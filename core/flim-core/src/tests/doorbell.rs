// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The doorbell, the app's side (decision 022). The relay is a small stand-in
//! here that writes down what it is asked; the real one is tested in
//! `servers/relay`.

use std::sync::{Arc, Mutex};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use prost::Message;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use super::{Pair, pair};
use crate::{
    chats,
    doorbell::{self, PushService},
    flim_data::FlimData,
    messages::ChatId,
    send,
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    method: String,
    path: String,
    authorised: Option<String>,
    body: String,
}

#[derive(Clone, Default)]
struct Relay {
    asked: Arc<Mutex<Vec<Asked>>>,
    /// Answer 401 to what needs a credential.
    forgets_everyone: Arc<Mutex<bool>>,
}

impl Relay {
    async fn start() -> (Self, String) {
        let relay = Self::default();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let serving = relay.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let relay = serving.clone();
                tokio::spawn(async move {
                    let mut buffer = vec![0_u8; 8192];
                    let mut read = 0;
                    let (head, body) = loop {
                        let n = stream.read(&mut buffer[read..]).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        read += n;
                        let text = String::from_utf8_lossy(&buffer[..read]).into_owned();
                        if let Some((head, body)) = text.split_once("\r\n\r\n") {
                            let length = head
                                .lines()
                                .find_map(|line| {
                                    line.to_lowercase()
                                        .strip_prefix("content-length:")
                                        .map(|v| v.trim().parse::<usize>().unwrap())
                                })
                                .unwrap_or(0);
                            if body.len() >= length {
                                break (head.to_owned(), body.to_owned());
                            }
                        }
                    };
                    let mut lines = head.lines();
                    let mut first = lines.next().unwrap().split(' ');
                    let (method, path) = (
                        first.next().unwrap().to_owned(),
                        first.next().unwrap().to_owned(),
                    );
                    let authorised = lines.find_map(|line| {
                        line.to_lowercase()
                            .starts_with("authorization:")
                            .then(|| line.split_once(':').unwrap().1.trim().to_owned())
                    });
                    relay.asked.lock().unwrap().push(Asked {
                        method: method.clone(),
                        path: path.clone(),
                        authorised: authorised.clone(),
                        body,
                    });
                    let forgets = *relay.forgets_everyone.lock().unwrap();
                    let (status, reply) = match (method.as_str(), path.as_str()) {
                        ("POST", "/v1/registrations") => {
                            ("201 Created", r#"{"credential":"credential-1"}"#)
                        }
                        ("POST", "/v1/ring") => ("202 Accepted", ""),
                        _ if forgets => ("401 Unauthorized", ""),
                        _ => ("204 No Content", ""),
                    };
                    let _ = stream
                        .write_all(format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}", reply.len()).as_bytes())
                        .await;
                });
            }
        });
        (relay, url)
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    fn paths(&self) -> Vec<String> {
        self.asked()
            .iter()
            .map(|a| format!("{} {}", a.method, a.path))
            .collect()
    }
}

fn hash_path(token: &[u8]) -> String {
    format!(
        "/v1/tokens/{}",
        URL_SAFE_NO_PAD.encode(Sha256::digest(token))
    )
}

async fn client(pair: &Pair) -> crate::client::Client {
    crate::client::Client::open(pair.db().clone()).unwrap()
}

fn known(pair: &Pair) {
    chats::accepted(pair.db(), &pair.chat()).unwrap();
}

async fn registered(pair: &Pair) -> (Relay, crate::client::Client) {
    let (relay, url) = Relay::start().await;
    doorbell::configure(pair.db(), &url).unwrap();
    let mut client = client(pair).await;
    doorbell::register(&mut client, "push-address", PushService::ApnsSandbox)
        .await
        .unwrap();
    (relay, client)
}

fn token_in(data: &[u8]) -> Option<Vec<u8>> {
    FlimData::decode(data).unwrap().doorbell_token
}

#[tokio::test]
async fn d022_registering_gives_the_relay_only_an_address_and_a_push_service() {
    let pair = pair().await;
    let (relay, client) = registered(&pair).await;
    let asked = relay.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].method.as_str(), asked[0].path.as_str()),
        ("POST", "/v1/registrations")
    );
    assert_eq!(asked[0].authorised, None);
    let body: serde_json::Value = serde_json::from_str(&asked[0].body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"push_address": "push-address", "service": "apns_sandbox"})
    );
    assert!(doorbell::is_registered(&client.db).unwrap());
}

#[tokio::test]
async fn d022_a_chat_gets_its_own_token_only_after_registering_and_accepting() {
    let pair = pair().await;
    known(&pair);
    // Not registered: no token.
    let mut client = client(&pair).await;
    assert_eq!(
        token_in(
            &send::own_flim_data(&mut client, &pair.chat(), false)
                .await
                .unwrap()
        ),
        None
    );
    let (relay, mut client) = registered(&pair).await;
    let first = token_in(
        &send::own_flim_data(&mut client, &pair.chat(), false)
            .await
            .unwrap(),
    )
    .unwrap();
    // The same chat keeps its token, and it is at the relay before anyone has it.
    let again = token_in(
        &send::own_flim_data(&mut client, &pair.chat(), false)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(first, again);
    assert_eq!(first.len(), 32);
    let puts: Vec<_> = relay
        .asked()
        .into_iter()
        .filter(|a| a.method == "PUT")
        .collect();
    assert_eq!(puts.len(), 1);
    assert_eq!(puts[0].path, hash_path(&first));
    assert_eq!(puts[0].authorised.as_deref(), Some("Bearer credential-1"));
    // Another chat has another token.
    let other = crate::messages::ChatId::Contact(pair.own());
    chats::accepted(pair.db(), &other).unwrap();
    let second = token_in(
        &send::own_flim_data(&mut client, &other, false)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_ne!(first, second);
}

#[tokio::test]
async fn d022_someone_who_is_waiting_for_approval_is_given_no_token() {
    let pair = pair().await;
    let (_, mut client) = registered(&pair).await;
    // Not accepted yet.
    assert_eq!(
        token_in(
            &send::own_flim_data(&mut client, &pair.chat(), false)
                .await
                .unwrap()
        ),
        None
    );
    known(&pair);
    assert!(
        token_in(
            &send::own_flim_data(&mut client, &pair.chat(), false)
                .await
                .unwrap()
        )
        .is_some()
    );
    crate::blocking::add_locally(pair.db(), &pair.chat()).unwrap();
    assert_eq!(
        token_in(
            &send::own_flim_data(&mut client, &pair.chat(), false)
                .await
                .unwrap()
        ),
        None
    );
}

fn they_give_a_token(pair: &Pair, token: &[u8]) {
    let mut data = FlimData::new();
    data.doorbell_token = Some(token.to_vec());
    pair.they_send(
        1_000,
        libsignal_service::content::DataMessage {
            body: Some("hi".into()),
            flim_data: Some(data.encode_to_vec()),
            ..Default::default()
        },
    );
}

#[tokio::test]
async fn d022_a_ring_sends_the_other_persons_token_and_nothing_else() {
    let pair = pair().await;
    known(&pair);
    let (relay, _) = registered(&pair).await;
    they_give_a_token(&pair, &[5; 32]);
    let before = relay.asked().len();
    doorbell::ring(pair.db(), &pair.chat()).await.unwrap();
    let asked = relay.asked();
    assert_eq!(asked.len(), before + 1);
    let ring = asked.last().unwrap();
    assert_eq!(
        (
            ring.method.as_str(),
            ring.path.as_str(),
            ring.authorised.clone()
        ),
        ("POST", "/v1/ring", None)
    );
    let body: serde_json::Value = serde_json::from_str(&ring.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"token": URL_SAFE_NO_PAD.encode([5_u8; 32])})
    );
    // A chat whose person gave no token rings nothing.
    let other = ChatId::Contact(pair.own());
    doorbell::ring(pair.db(), &other).await.unwrap();
    assert_eq!(relay.asked().len(), before + 1);
}

#[tokio::test]
async fn d022_a_token_in_a_group_is_kept_for_each_member_and_rung_for_each() {
    let pair = pair().await;
    let (relay, _) = registered(&pair).await;
    let group = ChatId::Group([6; 32]);
    doorbell::remember(pair.db(), &group, "member-a", &[1; 32]).unwrap();
    doorbell::remember(pair.db(), &group, "member-b", &[1; 32]).unwrap();
    doorbell::remember(pair.db(), &group, "member-c", &[2; 32]).unwrap();
    // Not a token.
    doorbell::remember(pair.db(), &group, "member-d", &[3; 4]).unwrap();
    doorbell::ring(pair.db(), &group).await.unwrap();
    let rings = relay
        .asked()
        .into_iter()
        .filter(|a| a.path == "/v1/ring")
        .count();
    assert_eq!(rings, 3);
    assert!(!doorbell::has_token_for(pair.db(), &group, "member-d").unwrap());
}

#[tokio::test]
async fn d022_muting_and_unmuting_keep_the_same_token_and_blocking_throws_it_away() {
    let pair = pair().await;
    known(&pair);
    let (relay, mut client) = registered(&pair).await;
    let token = token_in(
        &send::own_flim_data(&mut client, &pair.chat(), false)
            .await
            .unwrap(),
    )
    .unwrap();
    // Muted for a time: registered with a start time, so it works again by itself.
    doorbell::set_muted(pair.db(), &pair.chat(), Some(4_000_000_000_000)).unwrap();
    doorbell::sync(&mut client).await.unwrap();
    let last = relay
        .asked()
        .into_iter()
        .rfind(|a| a.method == "PUT")
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&last.body).unwrap(),
        serde_json::json!({"start_at": 4_000_000_000_000_i64})
    );
    // Muted for good: removed from the relay.
    doorbell::set_muted(pair.db(), &pair.chat(), Some(u64::MAX)).unwrap();
    doorbell::sync(&mut client).await.unwrap();
    assert_eq!(relay.asked().last().unwrap().method, "DELETE");
    assert_eq!(relay.asked().last().unwrap().path, hash_path(&token));
    // Unmuted: the same token, put back.
    doorbell::set_muted(pair.db(), &pair.chat(), None).unwrap();
    doorbell::sync(&mut client).await.unwrap();
    assert_eq!(relay.asked().last().unwrap().method, "PUT");
    assert_eq!(
        token_in(
            &send::own_flim_data(&mut client, &pair.chat(), false)
                .await
                .unwrap()
        ),
        Some(token.clone())
    );
    // Blocked: removed and thrown away; a new token is another one.
    crate::blocking::add_locally(pair.db(), &pair.chat()).unwrap();
    doorbell::sync(&mut client).await.unwrap();
    assert_eq!(relay.asked().last().unwrap().method, "DELETE");
    assert_eq!(doorbell::waiting(pair.db()).unwrap(), 0);
}

#[tokio::test]
async fn d022_a_relay_that_forgot_us_is_registered_with_again_and_gets_the_tokens_back() {
    let pair = pair().await;
    known(&pair);
    let (relay, mut client) = registered(&pair).await;
    let token = token_in(
        &send::own_flim_data(&mut client, &pair.chat(), false)
            .await
            .unwrap(),
    )
    .unwrap();
    *relay.forgets_everyone.lock().unwrap() = true;
    doorbell::set_muted(pair.db(), &pair.chat(), Some(4_000_000_000_000)).unwrap();
    doorbell::sync(&mut client).await.unwrap();
    // The credential was refused, so there is none now.
    assert!(!doorbell::is_registered(pair.db()).unwrap());
    *relay.forgets_everyone.lock().unwrap() = false;
    doorbell::register(&mut client, "push-address", PushService::Apns)
        .await
        .unwrap();
    assert!(doorbell::is_registered(pair.db()).unwrap());
    let puts: Vec<_> = relay
        .asked()
        .into_iter()
        .filter(|a| a.method == "PUT" && a.path == hash_path(&token))
        .collect();
    assert!(puts.len() >= 2);
    assert_eq!(doorbell::waiting(pair.db()).unwrap(), 0);
}

#[tokio::test]
async fn d022_a_changed_push_address_is_sent_with_the_credential() {
    let pair = pair().await;
    let (relay, mut client) = registered(&pair).await;
    doorbell::register(&mut client, "new-address", PushService::Apns)
        .await
        .unwrap();
    let last = relay
        .asked()
        .into_iter()
        .rfind(|a| a.path == "/v1/registrations/address")
        .unwrap();
    assert_eq!(
        (last.method.as_str(), last.authorised.as_deref()),
        ("PUT", Some("Bearer credential-1"))
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&last.body).unwrap(),
        serde_json::json!({"push_address": "new-address", "service": "apns"})
    );
}

#[tokio::test]
async fn d022_unlinking_takes_the_registration_away_from_the_relay() {
    let pair = pair().await;
    let (relay, _) = registered(&pair).await;
    doorbell::unregister(pair.db()).await.unwrap();
    assert_eq!(relay.paths().last().unwrap(), "DELETE /v1/registrations");
    assert!(!doorbell::is_registered(pair.db()).unwrap());
}

#[tokio::test]
async fn d009_a_registration_that_could_not_be_removed_is_removed_later_also_after_erasing() {
    let pair = pair().await;
    let (_, _) = registered(&pair).await;
    doorbell::configure(pair.db(), "http://127.0.0.1:1").unwrap();
    doorbell::unregister(pair.db()).await.unwrap();
    pair.db().erase().unwrap();
    let (relay, url) = Relay::start().await;
    doorbell::configure(pair.db(), &url).unwrap();
    doorbell::finish_leaving(pair.db()).await.unwrap();
    let asked = relay.asked();
    assert_eq!(
        (asked[0].method.as_str(), asked[0].authorised.as_deref()),
        ("DELETE", Some("Bearer credential-1"))
    );
    // Once.
    doorbell::finish_leaving(pair.db()).await.unwrap();
    assert_eq!(relay.asked().len(), 1);
}

#[tokio::test]
async fn d022_a_first_token_for_a_chat_that_is_muted_already_starts_when_the_mute_ends() {
    let pair = pair().await;
    known(&pair);
    let (relay, mut client) = registered(&pair).await;
    doorbell::set_muted(pair.db(), &pair.chat(), Some(4_000_000_000_000)).unwrap();
    send::own_flim_data(&mut client, &pair.chat(), false)
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&relay.asked().last().unwrap().body).unwrap(),
        serde_json::json!({"start_at": 4_000_000_000_000_i64})
    );
    // Muted for good: a token, but nothing at the relay.
    let other = ChatId::Contact(pair.own());
    chats::accepted(pair.db(), &other).unwrap();
    doorbell::set_muted(pair.db(), &other, Some(u64::MAX)).unwrap();
    let before = relay.asked().len();
    let data = send::own_flim_data(&mut client, &other, false)
        .await
        .unwrap();
    assert!(token_in(&data).is_some());
    assert_eq!(relay.asked().len(), before);
}
