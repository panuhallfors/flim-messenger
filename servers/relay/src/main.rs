// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The push relay (decision 022). There is no access log, and nothing about a
//! ring is written down: the service counts totals and nothing finer.

use std::{net::SocketAddr, sync::Arc};

use relay::{Relay, limits::Limits, push};

/// A file the operator keeps outside the repository. Its contents are used and
/// never printed. One that is named but cannot be read stops the relay, rather
/// than leaving it silently unable to ring.
fn file(variable: &str) -> Result<Option<Vec<u8>>, String> {
    std::env::var(variable)
        .ok()
        .map(|path| std::fs::read(path).map_err(|error| format!("{variable}: {error}")))
        .transpose()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let listen = std::env::var("LISTEN").unwrap_or_else(|_| "127.0.0.1:8788".into());
    let database = std::env::var("DATABASE_URL")?;
    let pool = flim_postgres::pool(
        &database,
        std::env::var_os("DATABASE_CA_FILE")
            .map(std::path::PathBuf::from)
            .as_deref(),
        8,
    )?;
    let store = relay::store::Store::new(pool)
        .await
        .map_err(|error| error.0)?;
    let services = push::Services::new(push::Keys {
        apns_key_pem: file("APNS_KEY_FILE")?,
        apns_key_id: std::env::var("APNS_KEY_ID").unwrap_or_default(),
        apns_team_id: std::env::var("APNS_TEAM_ID").unwrap_or_default(),
        apns_topic: std::env::var("APNS_TOPIC").unwrap_or_default(),
        fcm_service_account: file("FCM_SERVICE_ACCOUNT_FILE")?,
    })?;
    let relay = Relay::new(
        store,
        Arc::new(services),
        Limits::standard(),
        std::env::var("TRUST_PROXY").is_ok_and(|value| value == "1"),
    );
    let listener = tokio::net::TcpListener::bind(&listen).await?;
    eprintln!("relay listening on {listen}");
    axum::serve(
        listener,
        relay::router(relay.clone()).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stopped())
    .await?;
    relay.settle().await;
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
