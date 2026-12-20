// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Knowing about updates (decision 003).

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use crate::{
    db::{Db, DbKey},
    updates::{CHECK_EVERY_SECONDS, UpdateStatus, check, status_from_file, stored_status},
};

const FILE: &[u8] = br#"{"ios": {"newest": "0.3.0", "oldest": "0.2.0"},
                         "android": {"newest": "0.3.1", "oldest": "0.3.1"}}"#;

#[test]
fn d003_the_version_file_decides_whether_an_update_is_available_or_required() {
    let status = |platform, installed| status_from_file(FILE, platform, installed).unwrap();
    assert_eq!(status("ios", "0.3.0"), UpdateStatus::Current);
    assert_eq!(status("ios", "0.4.0"), UpdateStatus::Current);
    assert_eq!(status("ios", "0.2.9"), UpdateStatus::Available);
    assert_eq!(status("ios", "0.2"), UpdateStatus::Available);
    assert_eq!(status("ios", "0.1.9"), UpdateStatus::Required);
    assert_eq!(status("android", "0.3.0"), UpdateStatus::Required);
    // Versions are compared as numbers, not as text.
    assert_eq!(status("ios", "0.10.0"), UpdateStatus::Current);
    assert_eq!(status("ios", "0.3.0-beta"), UpdateStatus::Current);
}

#[test]
fn d003_a_file_or_version_that_cannot_be_read_is_an_error_not_a_guess() {
    assert!(status_from_file(b"not json", "ios", "0.3.0").is_err());
    assert!(status_from_file(FILE, "windows", "0.3.0").is_err());
    assert!(status_from_file(FILE, "ios", "one").is_err());
    assert!(status_from_file(FILE, "ios", "1.2.3.4").is_err());
}

/// Serves `FILE` and counts the requests, and keeps what the last one said.
async fn serve() -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/versions.json", listener.local_addr().unwrap());
    let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    tokio::spawn({
        let requests = requests.clone();
        async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = vec![0; 4096];
                let read = stream.read(&mut buffer).await.unwrap();
                requests
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buffer[..read]).to_lowercase());
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    FILE.len()
                );
                stream.write_all(head.as_bytes()).await.unwrap();
                stream.write_all(FILE).await.unwrap();
            }
        }
    });
    (url, requests)
}

#[tokio::test]
async fn d003_the_file_is_read_at_most_once_a_day_and_the_request_names_no_one() {
    let directory = tempfile::tempdir().unwrap();
    let db = Db::open(&directory.path().join("flim.sqlite"), &DbKey::generate()).unwrap();
    let (url, requests) = serve().await;

    assert_eq!(stored_status(&db).unwrap(), UpdateStatus::Current);
    let first = check(&db, &url, "ios", "0.1.0", 1_000).await.unwrap();
    assert_eq!(first, UpdateStatus::Required);
    // Within a day: no request, and the same answer.
    let again = check(&db, &url, "ios", "0.1.0", 1_000 + CHECK_EVERY_SECONDS - 2)
        .await
        .unwrap();
    assert_eq!(again, UpdateStatus::Required);
    assert_eq!(stored_status(&db).unwrap(), UpdateStatus::Required);
    // The update has been installed, which the same file tells without a request.
    let updated = check(&db, &url, "ios", "0.3.0", 1_000 + CHECK_EVERY_SECONDS - 1)
        .await
        .unwrap();
    assert_eq!(updated, UpdateStatus::Current);
    assert_eq!(requests.lock().unwrap().len(), 1);
    // After a day it reads again.
    let later = check(&db, &url, "ios", "0.3.0", 1_000 + CHECK_EVERY_SECONDS)
        .await
        .unwrap();
    assert_eq!(later, UpdateStatus::Current);
    assert_eq!(requests.lock().unwrap().len(), 2);

    let request = requests.lock().unwrap()[0].clone();
    for header in ["user-agent", "cookie", "authorization", "referer"] {
        assert!(!request.contains(header), "the request carries {header}");
    }
}

#[test]
fn d003_the_version_file_of_the_site_is_one_the_core_reads_and_the_app_is_current() {
    let file = include_bytes!("../../../../website/src/versions.json");
    let installed = "0.1.0";
    assert_eq!(
        crate::updates::status_from_file(file, "ios", installed).unwrap(),
        UpdateStatus::Current
    );
    assert_eq!(
        crate::updates::status_from_file(file, "ios", "0.0.1").unwrap(),
        UpdateStatus::Required
    );
}
