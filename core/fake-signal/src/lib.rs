// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! A fake Signal chat server for tests (decision 002): the part of Signal's
//! websocket that fetching uses, with the queue behaviour of the real server.
//!
//! - An envelope stays queued until the client answers 200. Any other answer,
//!   or a connection that ends first, leaves it queued for the next connection.
//! - "Queue empty" is sent once every queued envelope has been answered.
//! - An envelope queued while a client is connected is delivered at once.
//!
//! It speaks TLS with a certificate made for the test, which the client is
//! told to trust ([`FakeSignal::certificate_authority`]).

use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures::{SinkExt, StreamExt};
use libsignal_service::proto::{
    WebSocketMessage, WebSocketRequestMessage, WebSocketResponseMessage, web_socket_message,
};
use prost::Message;
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use tokio::{net::TcpListener, sync::Notify};
use tokio_rustls::{TlsAcceptor, rustls};
use tokio_tungstenite::tungstenite::{
    Message as Frame,
    handshake::server::{ErrorResponse, Request, Response},
    http::StatusCode,
};

/// What a client did, in order, for tests to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Connected,
    /// A connection the server turned away with this HTTP status.
    Refused(u16),
    /// The client answered the envelope with this token.
    Answered {
        token: u64,
        status: u32,
    },
    /// A request from the client, such as `GET /v1/keepalive`.
    Request(String),
}

struct Queued {
    token: u64,
    envelope: Vec<u8>,
}

#[derive(Default)]
struct Inner {
    queue: VecDeque<Queued>,
    next_token: u64,
    delay: Duration,
    refuse: Option<u16>,
    events: Vec<Event>,
    /// Raised by [`FakeSignal::drop_connections`]: connections older end.
    epoch: u64,
}

/// A running fake server. It stops when dropped.
pub struct FakeSignal {
    inner: Arc<Mutex<Inner>>,
    changed: Arc<Notify>,
    address: SocketAddr,
    certificate_authority: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeSignal {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeSignal {
    /// Starts listening on a free port of this machine.
    pub async fn start() -> Self {
        let (certificate_authority, acceptor) = tls();
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let address = listener.local_addr().expect("a local address");
        let inner = Arc::new(Mutex::new(Inner::default()));
        let changed = Arc::new(Notify::new());
        let task = tokio::spawn({
            let (inner, changed) = (inner.clone(), changed.clone());
            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let (inner, changed, acceptor) =
                        (inner.clone(), changed.clone(), acceptor.clone());
                    tokio::spawn(async move {
                        if let Ok(stream) = acceptor.accept(stream).await {
                            let _ = serve(stream, inner, changed).await;
                        }
                    });
                }
            }
        });
        Self {
            inner,
            changed,
            address,
            certificate_authority,
            task,
        }
    }

    /// The address clients connect to.
    pub fn url(&self) -> url::Url {
        format!("https://{}", self.address).parse().expect("a URL")
    }

    /// The certificate (PEM) that clients must trust.
    pub fn certificate_authority(&self) -> String {
        self.certificate_authority.clone()
    }

    /// Queues an envelope (its protobuf bytes), as if someone had sent it.
    pub fn queue(&self, envelope: Vec<u8>) {
        let mut inner = self.inner.lock().unwrap();
        let token = inner.next_token;
        inner.next_token += 1;
        inner.queue.push_back(Queued { token, envelope });
        drop(inner);
        self.changed.notify_one();
    }

    /// How many envelopes Signal still holds: those not answered with 200.
    pub fn queued(&self) -> usize {
        self.inner.lock().unwrap().queue.len()
    }

    /// Waits this long before delivering each envelope.
    pub fn set_delay(&self, delay: Duration) {
        self.inner.lock().unwrap().delay = delay;
    }

    /// Turns every new connection away with this HTTP status, such as 401
    /// (unlinked) or 499 (this version is too old); `None` accepts again.
    pub fn refuse_with(&self, status: Option<u16>) {
        self.inner.lock().unwrap().refuse = status;
    }

    /// Ends every connection now open, as a lost network would. Envelopes not
    /// answered stay queued.
    pub fn drop_connections(&self) {
        self.inner.lock().unwrap().epoch += 1;
    }

    pub fn events(&self) -> Vec<Event> {
        self.inner.lock().unwrap().events.clone()
    }
}

/// A certificate authority and a server certificate it signed, for 127.0.0.1.
fn tls() -> (String, TlsAcceptor) {
    // The client side installs its own provider in the same way.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let mut authority_params = CertificateParams::new(Vec::new()).expect("parameters");
    authority_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let authority_key = KeyPair::generate().expect("a key");
    let authority = authority_params
        .clone()
        .self_signed(&authority_key)
        .expect("a certificate");

    let leaf_key = KeyPair::generate().expect("a key");
    let leaf = CertificateParams::new(vec!["127.0.0.1".to_owned(), "localhost".to_owned()])
        .expect("parameters")
        .signed_by(&leaf_key, &Issuer::new(authority_params, authority_key))
        .expect("a certificate");

    let config = rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            rustls::pki_types::PrivateKeyDer::try_from(leaf_key.serialize_der()).expect("a key"),
        )
        .expect("a server configuration");
    (authority.pem(), TlsAcceptor::from(Arc::new(config)))
}

fn message(request: WebSocketRequestMessage) -> Frame {
    Frame::binary(
        WebSocketMessage {
            r#type: Some(web_socket_message::Type::Request.into()),
            request: Some(request),
            response: None,
        }
        .encode_to_vec(),
    )
}

async fn serve(
    stream: tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
    inner: Arc<Mutex<Inner>>,
    changed: Arc<Notify>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let refusal = inner.lock().unwrap().refuse;
    #[allow(clippy::result_large_err)] // The error type is the library's.
    let check = |request: &Request, response: Response| -> Result<Response, ErrorResponse> {
        if let Some(status) = refusal {
            inner.lock().unwrap().events.push(Event::Refused(status));
            let mut refused = ErrorResponse::new(None);
            *refused.status_mut() = StatusCode::from_u16(status).expect("a status");
            return Err(refused);
        }
        assert!(request.uri().path().starts_with("/v1/websocket/"));
        Ok(response)
    };
    let socket = tokio_tungstenite::accept_hdr_async(stream, check).await?;
    let epoch = {
        let mut inner = inner.lock().unwrap();
        inner.events.push(Event::Connected);
        inner.epoch
    };
    let (mut sink, mut incoming) = socket.split();

    // What the client has not answered yet: request id to envelope token.
    let waiting: Arc<Mutex<HashMap<u64, u64>>> = Arc::default();
    let answered = Arc::new(Notify::new());
    let (replies, mut to_send) = tokio::sync::mpsc::unbounded_channel::<Frame>();

    // Reads the client's frames at once, also while delivery waits.
    let mut reader = tokio::spawn({
        let (inner, waiting, answered) = (inner.clone(), waiting.clone(), answered.clone());
        async move {
            while let Some(Ok(frame)) = incoming.next().await {
                let Frame::Binary(bytes) = frame else {
                    continue;
                };
                let Ok(incoming) = WebSocketMessage::decode(bytes.as_ref()) else {
                    return;
                };
                if let Some(response) = incoming.response {
                    let (Some(id), Some(status)) = (response.id, response.status) else {
                        continue;
                    };
                    let token = waiting.lock().unwrap().remove(&id);
                    if let Some(token) = token {
                        let mut inner = inner.lock().unwrap();
                        inner.events.push(Event::Answered { token, status });
                        if status == 200 {
                            inner.queue.retain(|queued| queued.token != token);
                        }
                    }
                    answered.notify_one();
                } else if let Some(request) = incoming.request {
                    let line = format!(
                        "{} {}",
                        request.verb.unwrap_or_default(),
                        request.path.unwrap_or_default()
                    );
                    inner.lock().unwrap().events.push(Event::Request(line));
                    let _ = replies.send(Frame::binary(
                        WebSocketMessage {
                            r#type: Some(web_socket_message::Type::Response.into()),
                            request: None,
                            response: Some(WebSocketResponseMessage {
                                id: request.id,
                                status: Some(200),
                                message: Some("OK".into()),
                                headers: Vec::new(),
                                body: None,
                            }),
                        }
                        .encode_to_vec(),
                    ));
                }
            }
        }
    });

    let mut sent = HashSet::new();
    let mut next_id = 1_u64;
    let mut said_empty = false;
    loop {
        if inner.lock().unwrap().epoch != epoch {
            reader.abort();
            return Ok(());
        }
        while let Ok(frame) = to_send.try_recv() {
            sink.send(frame).await?;
        }
        let (next, delay) = {
            let inner = inner.lock().unwrap();
            let next = inner
                .queue
                .iter()
                .find(|queued| !sent.contains(&queued.token))
                .map(|queued| (queued.token, queued.envelope.clone()));
            (next, inner.delay)
        };
        let unanswered = waiting.lock().unwrap().len();
        match next {
            Some((token, envelope)) if unanswered < 256 => {
                tokio::select! {
                    () = tokio::time::sleep(delay) => {}
                    Some(frame) = to_send.recv() => {
                        sink.send(frame).await?;
                        continue;
                    }
                }
                waiting.lock().unwrap().insert(next_id, token);
                sink.send(message(WebSocketRequestMessage {
                    verb: Some("PUT".into()),
                    path: Some("/api/v1/message".into()),
                    body: Some(envelope),
                    headers: Vec::new(),
                    id: Some(next_id),
                }))
                .await?;
                sent.insert(token);
                next_id += 1;
                said_empty = false;
            }
            None if unanswered == 0 && !said_empty => {
                sink.send(message(WebSocketRequestMessage {
                    verb: Some("PUT".into()),
                    path: Some("/api/v1/queue/empty".into()),
                    body: None,
                    headers: Vec::new(),
                    id: Some(next_id),
                }))
                .await?;
                next_id += 1;
                said_empty = true;
            }
            _ => {
                tokio::select! {
                    Some(frame) = to_send.recv() => sink.send(frame).await?,
                    () = answered.notified() => {}
                    () = changed.notified() => {}
                    () = tokio::time::sleep(Duration::from_millis(50)) => {}
                    _ = &mut reader => return Ok(()),
                }
            }
        }
    }
}
