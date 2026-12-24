// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! Drives the core against Signal without a phone app. For dedicated test
//! accounts only, never a personal one.

mod helper;

use std::{
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use flim_core::{
    account::Account,
    blocking, chats,
    client::Client,
    contacts,
    db::{Db, DbKey},
    find, link,
    lock::FetchLock,
    messages::{self, ChatId, StoredMessage},
    receive::{self, Limits},
    send, storage,
};
use tokio::time::Instant;

#[derive(Parser)]
struct Args {
    /// Which test account. Each has its own database.
    #[arg(long, default_value = "test")]
    profile: String,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Link to a test account by scanning a code with its phone.
    Link {
        /// Let a link helper hold the connection, such as http://127.0.0.1:8787.
        #[arg(long, requires = "pairing")]
        helper: Option<String>,
        /// With --helper: the text of the pairing code that the /link page shows.
        #[arg(long, requires = "helper")]
        pairing: Option<String>,
        /// With --helper: wait this long after Signal's reply before finishing.
        #[arg(long, default_value_t = 0, requires = "helper")]
        finish_after: u64,
        #[arg(long, default_value = "Flim test")]
        name: String,
    },
    /// Fetch what Signal has queued.
    Receive {
        /// Stay connected this long after the queue is empty.
        #[arg(long, default_value_t = 2)]
        linger: u64,
    },
    /// Read contacts, groups and chat settings from the account's storage,
    /// and show how many there are.
    Storage,
    /// Look someone up by username or phone number, and show their chat.
    Find {
        who: String,
    },
    /// List the chats that have been seen.
    Chats,
    /// List the newest messages.
    Messages,
    /// Send a text message. CHAT is part of a chat id, or "self".
    Send {
        chat: String,
        text: String,
    },
    /// Send a message with nothing to display (decision 021).
    Hidden {
        chat: String,
    },
    /// Send growing hidden messages to find the largest Signal accepts.
    ProbeSize {
        chat: String,
    },
    /// Show whether a contact is known to use Flim.
    FlimUser {
        chat: String,
    },
    /// Fetch the block list from the main device, and show it.
    Blocked,
    /// Accept a message request.
    Accept {
        chat: String,
    },
    /// Block, as the answer to a message request or through the list.
    Block {
        chat: String,
        #[arg(long)]
        list: bool,
    },
    Unblock {
        chat: String,
    },
    /// Remove this device from the account and erase its data.
    Unlink,
}

/// Outside the repository, so that no account data can be committed.
fn data_directory(profile: &str) -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("no home directory")?;
    let directory = Path::new(&home).join(".local/share/flim-cli").join(profile);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&directory)?;
    Ok(directory)
}

fn open(directory: &Path) -> Result<Arc<Db>> {
    let key_file = directory.join("key");
    let key = if key_file.exists() {
        let mut bytes = Vec::new();
        std::fs::File::open(&key_file)?.read_to_end(&mut bytes)?;
        DbKey::from_bytes(&bytes)?
    } else {
        let key = DbKey::generate();
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&key_file)?
            .write_all(key.as_bytes())?;
        key
    };
    Ok(Db::open(&directory.join("flim.sqlite"), &key)?)
}

fn show_code(url: &str) {
    let code = qrcode::QrCode::new(url).expect("a short URL");
    let picture = code
        .render::<qrcode::render::unicode::Dense1x2>()
        .dark_color(qrcode::render::unicode::Dense1x2::Light)
        .light_color(qrcode::render::unicode::Dense1x2::Dark)
        .build();
    println!("{picture}\nOn the test phone: Signal › Settings › Linked devices › Link new device.");
}

/// The chat whose id contains `part`.
fn find_chat(db: &Db, part: &str) -> Result<ChatId> {
    if part == "self" {
        let account = Account::require(db)?;
        return Ok(ChatId::parse(&format!("c:{}", account.aci))?);
    }
    let matches: Vec<_> = messages::chats(db)?
        .into_iter()
        .filter(|id| id.contains(part))
        .collect();
    match matches.as_slice() {
        [one] => Ok(ChatId::parse(one)?),
        [] => bail!("no chat matches; run receive, then chats"),
        _ => bail!("several chats match"),
    }
}

/// Enough of a chat id to tell test chats apart.
fn short(id: &str) -> String {
    id.chars().take(10).collect()
}

fn show(message: &StoredMessage) {
    println!(
        "{} {} from {}: {}",
        short(&message.chat_id),
        if message.outgoing { "out" } else { "in " },
        short(&message.sender),
        if message.body.is_empty() {
            "(unsupported content)"
        } else {
            &message.body
        }
    );
}

async fn fetch(client: &mut Client, directory: &Path, linger: u64) -> Result<()> {
    let _lock = FetchLock::acquire(directory)?;
    let limits = Limits {
        deadline: Instant::now() + Duration::from_secs(60 + linger),
        linger: Duration::from_secs(linger),
    };
    let report = receive::fetch(client, limits, show).await?;
    println!(
        "{} envelopes, {} new messages, {} unreadable, queue emptied: {}",
        report.envelopes,
        report.new_messages.len(),
        report.unreadable,
        report.queue_emptied
    );
    Ok(())
}

async fn run(args: Args) -> Result<()> {
    let directory = data_directory(&args.profile)?;
    let db = open(&directory)?;

    if let Command::Link {
        helper,
        pairing,
        finish_after,
        name,
    } = &args.command
    {
        match (helper, pairing) {
            (Some(url), Some(pairing)) => {
                helper::link(db.clone(), url, pairing, name, *finish_after).await?;
            }
            _ => {
                link::link_direct(db.clone(), name, |url| show_code(&url), || {}, || false).await?;
            }
        }
        println!("Signal accepted the link. Registering keys…");
        let mut client = Client::open(db)?;
        client.refresh_registration().await?;
        println!("Linked as device {}.", client.account.device_id);
        return fetch(&mut client, &directory, 5).await;
    }

    let mut client = Client::open(db.clone())?;
    match args.command {
        Command::Link { .. } => unreachable!("handled above"),
        Command::Receive { linger } => {
            client.refresh_registration().await?;
            fetch(&mut client, &directory, linger).await?;
        }
        Command::Storage => {
            storage::read_now(&mut client).await?;
            let own = client.own_service_id();
            let shown = chats::list(&db, &own, chats::ChatFilter::All, messages::now())?;
            println!(
                "contacts: {}, groups: {}, pinned: {}, muted: {}, state: {:?}",
                contacts::list(&db)?.len(),
                shown.iter().filter(|c| c.chat_id.starts_with("g:")).count(),
                shown.iter().filter(|c| c.pinned).count(),
                chats::muted_count(&db, messages::now())?,
                storage::state(&db, messages::now())?,
            );
        }
        Command::Find { who } => {
            let chat = if who.starts_with('+') {
                find::by_phone_number(&mut client, &who).await?
            } else {
                find::by_username(&mut client, &who).await?
            };
            println!("{}", chat.as_deref().unwrap_or("nobody found"));
        }
        Command::Chats => messages::chats(&db)?.iter().for_each(|id| println!("{id}")),
        Command::Messages => messages::recent(&db, 30)?.iter().rev().for_each(show),
        Command::Send { chat, text } => {
            send::send_text(&mut client, &find_chat(&db, &chat)?, &text).await?;
            println!("Sent.");
        }
        Command::Hidden { chat } => {
            send::send_hidden(&mut client, &find_chat(&db, &chat)?).await?;
            println!("Sent a hidden message.");
        }
        Command::ProbeSize { chat } => {
            for (kib, refused) in send::probe_sizes(&mut client, &find_chat(&db, &chat)?).await? {
                match refused {
                    None => println!("{kib} KiB: accepted"),
                    Some(error) => println!("{kib} KiB: refused ({error})"),
                }
            }
        }
        Command::FlimUser { chat } => {
            let ChatId::Contact(id) = find_chat(&db, &chat)? else {
                bail!("not a contact");
            };
            match messages::flim_user_seen(&db, &id)? {
                Some(at) => println!("Uses Flim, last seen {} s ago.", (send::now() - at) / 1000),
                None => println!("Not known to use Flim."),
            }
        }
        Command::Blocked => {
            blocking::request_list(&mut client).await?;
            println!("Asked the main device. Waiting for the answer…");
            fetch(&mut client, &directory, 10).await?;
            for (kind, value) in blocking::entries(&db)? {
                println!("{kind} {}", short(&value));
            }
        }
        Command::Accept { chat } => {
            blocking::accept(&mut client, &find_chat(&db, &chat)?).await?;
            println!("Sent: accepted.");
        }
        Command::Block { chat, list } => {
            let chat = find_chat(&db, &chat)?;
            if list {
                blocking::set_in_list(&mut client, &chat, true).await?;
            } else {
                blocking::block(&mut client, &chat).await?;
            }
            println!("Sent: blocked.");
        }
        Command::Unblock { chat } => {
            blocking::set_in_list(&mut client, &find_chat(&db, &chat)?, false).await?;
            println!("Sent: unblocked.");
        }
        Command::Unlink => {
            client.unlink().await?;
            println!("Unlinked and erased.");
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    // Off unless asked for: the libraries log full account identifiers.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("FLIM_LOG")
                .unwrap_or_else(|_| "off".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run(args))
}
