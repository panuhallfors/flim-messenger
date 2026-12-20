// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Flim's transcription service (decision 027), and its admin tool: the same
//! program, started as a one-off Job with `generate`, `revoke <id>` or
//! `remove <id>`. There is no access log. Audio, text and codes are never
//! written down; a code is printed only when it is generated.

use std::{net::SocketAddr, sync::Arc};

use transcription::{
    Service,
    api::Maker,
    cortecs::{self, Cortecs},
    limits::Limits,
    store::Store,
};

async fn store() -> Result<Store, Box<dyn std::error::Error>> {
    let pool = flim_postgres::pool(
        &std::env::var("DATABASE_URL")?,
        std::env::var_os("DATABASE_CA_FILE")
            .map(std::path::PathBuf::from)
            .as_deref(),
        8,
    )?;
    Ok(Store::new(pool).await.map_err(|error| error.0)?)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["generate"] => {
            let (code, id) = store().await?.generate().await.map_err(|e| e.0)?;
            println!("code: {code}\nid: {id}");
            Ok(())
        }
        ["revoke", id] => {
            let found = store().await?.revoke(id).await.map_err(|e| e.0)?;
            println!("{}", if found { "revoked" } else { "no such id" });
            Ok(())
        }
        ["remove", id] => {
            let found = store().await?.remove(id).await.map_err(|e| e.0)?;
            println!("{}", if found { "removed" } else { "no such id" });
            Ok(())
        }
        [] => serve().await,
        _ => Err("usage: transcription [generate | revoke <id> | remove <id>]".into()),
    }
}

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let listen = std::env::var("LISTEN").unwrap_or_else(|_| "127.0.0.1:8789".into());
    // The key is in a file the operator keeps outside the repository. Its
    // contents are used and never printed.
    let key = std::fs::read_to_string(std::env::var("CORTECS_KEY_FILE")?)?;
    let maker: Arc<dyn Maker> = Arc::new(Cortecs::new(cortecs::ADDRESS, key.trim()));
    let service = Service::new(
        store().await?,
        maker,
        Limits::standard(),
        std::env::var("TRUST_PROXY").is_ok_and(|value| value == "1"),
    );
    let listener = tokio::net::TcpListener::bind(&listen).await?;
    eprintln!("transcription listening on {listen}");
    axum::serve(
        listener,
        transcription::router(service).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stopped())
    .await?;
    Ok(())
}

/// Waits until the service is told to stop: by Kubernetes, or with Ctrl-C.
async fn stopped() {
    use tokio::signal::unix::{SignalKind, signal};
    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        return std::future::pending().await;
    };
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
