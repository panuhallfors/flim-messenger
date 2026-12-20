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
    let config = sessions::Config {
        allow_origin: std::env::var("ALLOW_ORIGIN").unwrap_or_else(|_| "https://flim.me".into()),
        // Only a test points the helper at a Signal of its own.
        signal_url: std::env::var("SIGNAL_URL").unwrap_or_else(|_| signal::URL.into()),
        signal_extra_root: std::env::var("SIGNAL_EXTRA_ROOT_FILE")
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok()),
        trust_proxy: std::env::var("TRUST_PROXY").is_ok_and(|value| value == "1"),
        ..sessions::Config::default()
    };
    let app = sessions::router_with(sessions::Sessions::default(), config)
        .into_make_service_with_connect_info::<std::net::SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(stopped())
        .await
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
