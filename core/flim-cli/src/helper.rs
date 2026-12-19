// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Linking through a link helper (decision 008). The client is in the core.

use std::{sync::Arc, time::Duration};

use anyhow::Result;
use flim_core::{
    db::Db,
    link::{LinkingKey, PairingCode, helper_reply},
};

pub async fn link(
    db: Arc<Db>,
    helper: &str,
    pairing: &str,
    device_name: &str,
    finish_after: u64,
) -> Result<()> {
    let key = LinkingKey::generate();
    let reply = helper_reply(helper, &PairingCode::parse(pairing)?, &key).await?;
    if finish_after > 0 {
        println!("Signal replied. Finishing in {finish_after} s…");
        tokio::time::sleep(Duration::from_secs(finish_after)).await;
    }
    // A test tool: it never agrees to replace another account's chats.
    key.finish(db, &reply, device_name, || false).await?;
    Ok(())
}
