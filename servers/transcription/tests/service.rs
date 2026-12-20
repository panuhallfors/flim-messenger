// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Decision 027, against a real PostgreSQL that the test starts for itself.
//! Cortecs is faked by a small web server that records what it was asked.

use std::{
    net::SocketAddr,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

use flim_brief::{
    Audio, Failure,
    wire::{BriefRequest, CodeState},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use transcription::{Service, api::Maker, cortecs::Cortecs, limits::Limits, router, store::Store};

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
            .args(["-A", "trust", "-U", "transcription"])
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
        config.user("transcription");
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

/// Cortecs, pretending: answers the two requests, and keeps what it was sent.
#[derive(Default)]
struct Seen {
    requests: Mutex<Vec<(String, String)>>,
}

async fn fake_cortecs(seen: Arc<Seen>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut data = Vec::new();
                let mut chunk = [0_u8; 65536];
                loop {
                    let n = stream.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    data.extend_from_slice(&chunk[..n]);
                    let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") else {
                        continue;
                    };
                    let head = String::from_utf8_lossy(&data[..at]).to_string();
                    let length = head
                        .to_lowercase()
                        .lines()
                        .find_map(|l| {
                            l.strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if data.len() < at + 4 + length {
                        continue;
                    }
                    let body = String::from_utf8_lossy(&data[at + 4..]).to_string();
                    let transcribing = head.contains("audio/transcriptions");
                    seen.requests.lock().unwrap().push((head.clone(), body));
                    let answer = if transcribing {
                        r#"{"text":"See you at six."}"#.to_owned()
                    } else {
                        r#"{"choices":[{"message":{"content":"{\"title\":\"Plans\",\"summary\":\"See you at six.\"}"}}]}"#.to_owned()
                    };
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                        answer.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                    return;
                }
            });
        }
    });
    address
}

struct Running {
    _postgres: Postgres,
    store: Store,
    url: String,
    seen: Arc<Seen>,
}

async fn start(limits: Limits) -> Running {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let postgres = Postgres::start();
    let store = Store::new(postgres.pool()).await.unwrap();
    let seen = Arc::new(Seen::default());
    let cortecs = fake_cortecs(seen.clone()).await;
    let maker: Arc<dyn Maker> = Arc::new(Cortecs::new(&cortecs, "flims-own-key"));
    let service = Service::new(store.clone(), maker, limits, false);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(
            listener,
            router(service).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    Running {
        _postgres: postgres,
        store,
        url,
        seen,
    }
}

fn audio() -> Audio {
    Audio {
        bytes: b"sound".to_vec(),
        content_type: "audio/mp4".into(),
    }
}

fn request() -> BriefRequest {
    BriefRequest {
        context: Vec::new(),
        duration_seconds: Some(12),
    }
}

#[tokio::test]
async fn d027_a_valid_code_gets_a_brief_made_through_cortecs_with_flims_own_key() {
    let run = start(Limits::standard()).await;
    let (code, _id) = run.store.generate().await.unwrap();
    let brief = flim_brief::service::make(&run.url, &code, &audio(), &request())
        .await
        .unwrap();
    assert_eq!(
        (
            brief.title.as_str(),
            brief.summary.as_str(),
            brief.transcript.as_str()
        ),
        ("Plans", "See you at six.", "See you at six.")
    );
    let seen = run.seen.requests.lock().unwrap();
    assert_eq!(seen.len(), 2);
    let (head, body) = &seen[0];
    assert!(head.to_lowercase().contains("bearer flims-own-key"));
    assert!(body.contains("faster-whisper-large-v3"));
    // The user's code never goes on to Cortecs.
    assert!(
        !seen
            .iter()
            .any(|(head, body)| head.contains(&code) || body.contains(&code))
    );
    let (_, chat) = &seen[1];
    for part in [
        "ministral-8b:latest",
        "\"preference\":\"speed\"",
        "\"eu_native\":true",
        "\"allow_zero_data_retention\":true",
    ] {
        assert!(chat.contains(part), "{part}");
    }
}

#[tokio::test]
async fn d027_an_unknown_or_revoked_code_is_refused_and_the_check_tells_which() {
    let run = start(Limits::standard()).await;
    let (code, id) = run.store.generate().await.unwrap();
    assert_eq!(
        flim_brief::service::check(&run.url, &code).await.unwrap(),
        CodeState::Valid
    );
    assert_eq!(
        flim_brief::service::check(&run.url, "nonsense")
            .await
            .unwrap(),
        CodeState::Unknown
    );
    assert!(run.store.revoke(&id).await.unwrap());
    assert_eq!(
        flim_brief::service::check(&run.url, &code).await.unwrap(),
        CodeState::Revoked
    );
    for bad in [code.as_str(), "nonsense"] {
        assert_eq!(
            flim_brief::service::make(&run.url, bad, &audio(), &request())
                .await
                .unwrap_err(),
            Failure::SignInRefused
        );
    }
    assert!(
        run.seen.requests.lock().unwrap().is_empty(),
        "Cortecs is not asked for a refused code"
    );
}

#[tokio::test]
async fn d027_a_revoked_code_stays_revoked_and_a_removed_one_is_unknown() {
    let run = start(Limits::standard()).await;
    let (code, id) = run.store.generate().await.unwrap();
    run.store.revoke(&id).await.unwrap();
    run.store.revoke(&id).await.unwrap();
    assert_eq!(run.store.state(&code).await.unwrap(), CodeState::Revoked);
    assert!(run.store.remove(&id).await.unwrap());
    assert_eq!(run.store.state(&code).await.unwrap(), CodeState::Unknown);
    assert!(!run.store.revoke(&id).await.unwrap());
}

#[tokio::test]
async fn d027_the_same_code_works_on_more_than_one_phone() {
    let run = start(Limits::standard()).await;
    let (code, _) = run.store.generate().await.unwrap();
    for _ in 0..2 {
        assert!(
            flim_brief::service::make(&run.url, &code, &audio(), &request())
                .await
                .is_ok()
        );
    }
}

#[tokio::test]
async fn d027_a_voice_message_over_30_minutes_is_refused_as_too_long() {
    let run = start(Limits::standard()).await;
    let (code, _) = run.store.generate().await.unwrap();
    let long = BriefRequest {
        context: Vec::new(),
        duration_seconds: Some(30 * 60 + 1),
    };
    assert_eq!(
        flim_brief::service::make(&run.url, &code, &audio(), &long)
            .await
            .unwrap_err(),
        Failure::TooLong
    );
    let exactly = BriefRequest {
        context: Vec::new(),
        duration_seconds: Some(30 * 60),
    };
    assert!(
        flim_brief::service::make(&run.url, &code, &audio(), &exactly)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn d027_one_source_may_not_ask_over_and_over() {
    let run = start(Limits::new(Duration::from_secs(60), 3)).await;
    let (code, _) = run.store.generate().await.unwrap();
    let mut last = Ok(CodeState::Valid);
    for _ in 0..5 {
        last = flim_brief::service::check(&run.url, &code).await;
    }
    assert_eq!(last.unwrap_err(), Failure::TooManyRequests);
}

#[tokio::test]
async fn d027_only_hashes_of_codes_are_kept_and_nothing_about_a_brief() {
    let run = start(Limits::standard()).await;
    let (code, id) = run.store.generate().await.unwrap();
    flim_brief::service::make(&run.url, &code, &audio(), &request())
        .await
        .unwrap();
    assert!(code.len() >= 64, "a code is a long random secret");
    let client = run._postgres.pool().get().await.unwrap();
    let tables = client
        .query(
            "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public'",
            &[],
        )
        .await
        .unwrap();
    let names: Vec<String> = tables.iter().map(|row| row.get(0)).collect();
    assert_eq!(names, ["codes"]);
    let columns = client
        .query("SELECT column_name FROM information_schema.columns WHERE table_name = 'codes' ORDER BY 1", &[])
        .await
        .unwrap();
    let columns: Vec<String> = columns.iter().map(|row| row.get(0)).collect();
    assert_eq!(columns, ["hash", "id", "revoked"]);
    let stored = client
        .query_one("SELECT hash FROM codes", &[])
        .await
        .unwrap()
        .get::<_, Vec<u8>>(0);
    assert_eq!(stored, transcription::store::hash(&code));
    assert!(!String::from_utf8_lossy(&stored).contains(&code));
    // The id cannot be used as a code.
    assert_eq!(run.store.state(&id).await.unwrap(), CodeState::Unknown);
}
