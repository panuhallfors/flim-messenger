// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Holds Flim's linking connection while the user is in Signal (decision 008).
//! Sessions exist only in memory, and nothing about them is logged.

mod sessions;
mod signal;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let address = std::env::var("LISTEN").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let listener = tokio::net::TcpListener::bind(&address).await?;
    eprintln!("link-helper listening on {address}");
    axum::serve(listener, sessions::router(sessions::Sessions::default()))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
}
