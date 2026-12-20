// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The connection to a PostgreSQL server that requires TLS, with a certificate
//! made for the test. Nothing here is a real certificate or key.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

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

struct Server {
    directory: tempfile::TempDir,
    child: Child,
}

fn certificate(folder: &Path, name: &str) {
    let status = Command::new("openssl")
        .args([
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-nodes",
            "-days",
            "2",
        ])
        .args([
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=DNS:localhost",
            "-addext",
            "basicConstraints=critical,CA:FALSE",
        ])
        .arg("-keyout")
        .arg(folder.join(format!("{name}.key")))
        .arg("-out")
        .arg(folder.join(format!("{name}.crt")))
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
}

impl Server {
    fn start(port: u16) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let data = directory.path().join("data");
        assert!(
            Command::new(binary("initdb"))
                .arg("-D")
                .arg(&data)
                .args(["-A", "trust", "-U", "postgres"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success()
        );
        certificate(directory.path(), "server");
        certificate(directory.path(), "other");
        // The server refuses a key that others can read.
        let key = directory.path().join("server.key");
        Command::new("chmod").arg("600").arg(&key).status().unwrap();
        let child = Command::new(binary("postgres"))
            .arg("-D")
            .arg(&data)
            .arg("-k")
            .arg(directory.path())
            .args([
                "-c",
                "listen_addresses=127.0.0.1",
                "-c",
                &format!("port={port}"),
                "-c",
                "ssl=on",
            ])
            .arg("-c")
            .arg(format!(
                "ssl_cert_file={}",
                directory.path().join("server.crt").display()
            ))
            .arg("-c")
            .arg(format!("ssl_key_file={}", key.display()))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let server = Self { directory, child };
        for _ in 0..100 {
            let ready = Command::new(binary("pg_isready"))
                .args(["-h", "127.0.0.1", "-p", &port.to_string()])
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
}

impl Drop for Server {
    fn drop(&mut self) {
        // Asked to stop, not killed: a killed one leaves its shared memory behind,
        // which fills /dev/shm after some runs.
        let _ = Command::new("kill")
            .args(["-INT", &self.child.id().to_string()])
            .status();
        let _ = self.child.wait();
    }
}

async fn ask(url: &str, ca: Option<&Path>) -> Result<i32, String> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let pool = flim_postgres::pool(url, ca, 2).map_err(|e| e.to_string())?;
    let client = pool.get().await.map_err(|e| e.to_string())?;
    let row = client
        .query_one("SELECT 1", &[])
        .await
        .map_err(|e| e.to_string())?;
    Ok(row.get(0))
}

#[tokio::test]
async fn a_server_that_requires_tls_is_reached_with_its_own_authority_and_no_other() {
    let server = Server::start(55432);
    let url = "postgres://postgres@localhost:55432/postgres?sslmode=require";
    let own = server.directory.path().join("server.crt");
    let other = server.directory.path().join("other.crt");
    assert_eq!(ask(url, Some(&own)).await, Ok(1));
    // A certificate from another authority is not trusted.
    assert!(ask(url, Some(&other)).await.is_err());
    // TLS without the file of an authority is not attempted.
    assert!(ask(url, None).await.is_err());
}

#[tokio::test]
async fn without_sslmode_the_connection_is_plain() {
    let server = Server::start(55433);
    // The server allows plain connections too; the point is that none is asked for TLS.
    let url = "postgres://postgres@127.0.0.1:55433/postgres?sslmode=disable";
    assert_eq!(ask(url, None).await, Ok(1));
    drop(server);
}
