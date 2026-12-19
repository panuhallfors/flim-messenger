// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The push relay (decision 022). There is no access log, and nothing about a
//! ring is written down: the service counts totals and nothing finer.

use std::{net::SocketAddr, sync::Arc};

use relay::{Relay, limits::Limits, push};

fn file(variable: &str) -> Option<Vec<u8>> {
    // A path to a file the operator keeps outside the repository. Its contents
    // are used and never printed.
    std::env::var(variable)
        .ok()
        .and_then(|path| std::fs::read(path).ok())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let listen = std::env::var("LISTEN").unwrap_or_else(|_| "127.0.0.1:8788".into());
    let database = std::env::var("DATABASE_URL")?;
    let config: tokio_postgres::Config = database.parse()?;
    let manager = deadpool_postgres::Manager::new(config, tokio_postgres::NoTls);
    let pool = deadpool_postgres::Pool::builder(manager)
        .max_size(8)
        .build()?;
    let store = relay::store::Store::new(pool)
        .await
        .map_err(|error| error.0)?;
    let services = push::Services::new(push::Keys {
        apns_key_pem: file("APNS_KEY_FILE"),
        apns_key_id: std::env::var("APNS_KEY_ID").unwrap_or_default(),
        apns_team_id: std::env::var("APNS_TEAM_ID").unwrap_or_default(),
        apns_topic: std::env::var("APNS_TOPIC").unwrap_or_default(),
        fcm_service_account: file("FCM_SERVICE_ACCOUNT_FILE"),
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
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    relay.settle().await;
    Ok(())
}
