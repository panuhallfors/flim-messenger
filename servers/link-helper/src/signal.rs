// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! One linking connection to Signal. The helper passes on what Signal says and
//! can read none of it: the reply is encrypted to Flim's key.

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use prost::Message;
use reqwest_websocket::{Message as Frame, Upgrade};

pub const URL: &str = "wss://chat.signal.org/v1/websocket/provisioning/";
const KEEPALIVE: Duration = Duration::from_secs(30);
const USER_AGENT: &str = concat!("Flim/", env!("CARGO_PKG_VERSION"), " (link-helper)");

/// Signal has its own certificate authority.
const ROOTS: [&str; 2] = [
    include_str!("../../../core/vendor/libsignal-service-rs/certs/signal-root-ca-2022-01-26.pem"),
    include_str!("../../../core/vendor/libsignal-service-rs/certs/signal-root-ca-2026-06-16.pem"),
];

#[derive(Clone, PartialEq, Message)]
struct Request {
    #[prost(string, optional, tag = "1")]
    verb: Option<String>,
    #[prost(string, optional, tag = "2")]
    path: Option<String>,
    #[prost(bytes = "vec", optional, tag = "3")]
    body: Option<Vec<u8>>,
    #[prost(uint64, optional, tag = "4")]
    id: Option<u64>,
}

#[derive(Clone, PartialEq, Message)]
struct Response {
    #[prost(uint64, optional, tag = "1")]
    id: Option<u64>,
    #[prost(uint32, optional, tag = "2")]
    status: Option<u32>,
    #[prost(string, optional, tag = "3")]
    message: Option<String>,
}

const REQUEST: i32 = 1;
const RESPONSE: i32 = 2;

#[derive(Clone, PartialEq, Message)]
struct Envelope {
    #[prost(int32, optional, tag = "1")]
    kind: Option<i32>,
    #[prost(message, optional, tag = "2")]
    request: Option<Request>,
    #[prost(message, optional, tag = "3")]
    response: Option<Response>,
}

#[derive(Clone, PartialEq, Message)]
struct Address {
    #[prost(string, optional, tag = "1")]
    address: Option<String>,
}

/// What Signal sends on a linking connection.
pub enum Event {
    /// The address for the code Signal scans.
    Address(String),
    /// The encrypted reply, after the code was scanned.
    Reply(Vec<u8>),
}

#[derive(Debug)]
pub struct Failed;

/// The client for the linking connections. Only Signal's own certificate
/// authorities are trusted, and `extra_root` (PEM) only when a test points the
/// helper at a Signal of its own.
pub fn client(extra_root: Option<&str>) -> reqwest::Client {
    // Fails only if a provider is already installed.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let roots = ROOTS.iter().copied().chain(extra_root);
    reqwest::Client::builder()
        .tls_certs_only(
            roots.map(|pem| reqwest::Certificate::from_pem(pem.as_bytes()).expect("certificate")),
        )
        .user_agent(USER_AGENT)
        .http1_only()
        .connect_timeout(Duration::from_secs(10))
        .build()
        .expect("built-in client settings")
}

/// Holds a connection until Signal closes it, reporting what arrives.
pub async fn listen(
    client: &reqwest::Client,
    url: &str,
    mut on: impl FnMut(Event),
) -> Result<(), Failed> {
    let mut socket = client
        .get(url)
        .upgrade()
        .send()
        .await
        .map_err(|_| Failed)?
        .into_websocket()
        .await
        .map_err(|_| Failed)?;

    let mut keepalive = tokio::time::interval(KEEPALIVE);
    keepalive.tick().await;
    let mut request_id = 0;
    loop {
        tokio::select! {
            _ = keepalive.tick() => {
                request_id += 1;
                let envelope = Envelope {
                    kind: Some(REQUEST),
                    request: Some(Request {
                        verb: Some("GET".into()),
                        path: Some("/v1/keepalive/provisioning".into()),
                        body: None,
                        id: Some(request_id),
                    }),
                    response: None,
                };
                socket
                    .send(Frame::Binary(envelope.encode_to_vec().into()))
                    .await
                    .map_err(|_| Failed)?;
            }
            frame = socket.next() => {
                let bytes = match frame {
                    Some(Ok(Frame::Binary(bytes))) => bytes,
                    Some(Ok(Frame::Close { .. })) | None => return Ok(()),
                    Some(Ok(_)) => continue,
                    Some(Err(_)) => return Err(Failed),
                };
                let Some(request) = Envelope::decode(bytes).map_err(|_| Failed)?.request else {
                    continue;
                };
                let body = request.body.unwrap_or_default();
                match request.path.as_deref() {
                    Some("/v1/address") => {
                        if let Some(address) = Address::decode(&*body).map_err(|_| Failed)?.address {
                            on(Event::Address(address));
                        }
                    }
                    Some("/v1/message") => on(Event::Reply(body)),
                    _ => {}
                }
                let ok = Envelope {
                    kind: Some(RESPONSE),
                    request: None,
                    response: Some(Response {
                        id: request.id,
                        status: Some(200),
                        message: Some("OK".into()),
                    }),
                };
                socket
                    .send(Frame::Binary(ok.encode_to_vec().into()))
                    .await
                    .map_err(|_| Failed)?;
            }
        }
    }
}
