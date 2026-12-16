// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Linking through a link helper (decision 008).

use std::{sync::Arc, time::Duration};

use anyhow::{Result, bail};
use flim_core::{db::Db, link::LinkingKey};
use reqwest::{Response, StatusCode};
use serde::Deserialize;

#[derive(Deserialize)]
struct Session {
    session: String,
    token: String,
}

async fn get(client: &reqwest::Client, url: String, token: &str) -> Result<Option<Response>> {
    let response = client.get(url).bearer_auth(token).send().await?;
    match response.status() {
        StatusCode::OK => Ok(Some(response)),
        StatusCode::NO_CONTENT => Ok(None),
        StatusCode::NOT_FOUND => bail!("the helper's session has ended"),
        status => bail!("the helper answered {status}"),
    }
}

pub async fn link(
    db: Arc<Db>,
    helper: &str,
    device_name: &str,
    finish_after: u64,
    show: impl Fn(&str),
) -> Result<()> {
    let client = reqwest::Client::new();
    let session: Session = client
        .post(format!("{helper}/v1/sessions"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let base = format!("{helper}/v1/sessions/{}", session.session);
    let key = LinkingKey::generate();
    let mut shown = String::new();

    let reply = loop {
        if let Some(reply) = get(&client, format!("{base}/reply"), &session.token).await? {
            break reply.bytes().await?;
        }
        if let Some(address) = get(&client, format!("{base}/address"), &session.token).await? {
            let address = address.text().await?;
            if address != shown {
                show(&key.url(&address));
                shown = address;
            }
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    };

    if finish_after > 0 {
        println!("Signal replied. Finishing in {finish_after} s…");
        tokio::time::sleep(Duration::from_secs(finish_after)).await;
    }
    key.finish(db, &reply, device_name).await?;
    Ok(())
}
