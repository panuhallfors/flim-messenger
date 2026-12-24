// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! One encrypted SQLite database, shared by the app, the notification
//! extension and background tasks (decisions 002 and 009).

use std::{
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension};

use crate::{Error, Result};

const SCHEMA: &str = include_str!("schema.sql");
const SCHEMA_VERSION: u32 = 1;

/// Length of [`DbKey`]: 32 bytes of key and 16 of salt.
pub const KEY_LENGTH: usize = 48;

/// The raw database key. It is made by the app and kept in secure storage.
#[derive(Clone)]
pub struct DbKey([u8; KEY_LENGTH]);

impl DbKey {
    pub fn generate() -> Self {
        let mut bytes = [0; KEY_LENGTH];
        rand::Rng::fill(&mut rand::rng(), &mut bytes[..]);
        Self(bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        bytes
            .try_into()
            .map(Self)
            .map_err(|_| Error::Invalid("database key length"))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

pub struct Db {
    connection: Mutex<Connection>,
    failed: AtomicBool,
}

impl Db {
    pub fn open(path: &Path, key: &DbKey) -> Result<Arc<Self>> {
        let connection = Connection::open(path)?;
        // Raw key and salt, so that no time is spent on key derivation. The
        // first 32 bytes of the file stay readable, which lets iOS see an
        // SQLite database and not stop a suspended process that has it open.
        connection.execute_batch(&format!(
            "PRAGMA key = \"x'{}'\"; PRAGMA cipher_plaintext_header_size = 32;",
            hex::encode(key.0)
        ))?;
        connection.busy_timeout(Duration::from_secs(5))?;
        // FULL: a message is on disk before Signal is told to delete it.
        connection.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA secure_delete = ON;
             PRAGMA cache_size = -2000; PRAGMA foreign_keys = ON;",
        )?;
        migrate(&connection)?;
        Ok(Arc::new(Self {
            connection: Mutex::new(connection),
            failed: AtomicBool::new(false),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        // A panic while the lock was held leaves SQLite consistent.
        self.connection
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Runs statements. A failure is remembered until [`Db::take_failure`], so
    /// that a message whose state could not be stored is not acknowledged, also
    /// when a library in between swallows the error.
    pub fn run<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let result = f(&self.lock());
        if result.is_err() {
            self.failed.store(true, Ordering::SeqCst);
        }
        result
    }

    /// Runs statements that must happen together, also inside a transaction.
    pub fn atomically<T>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        self.run(|connection| {
            connection.execute_batch("SAVEPOINT atomically")?;
            match f(connection) {
                Ok(value) => {
                    connection.execute_batch("RELEASE atomically")?;
                    Ok(value)
                }
                Err(error) => {
                    connection.execute_batch("ROLLBACK TO atomically; RELEASE atomically")?;
                    Err(error)
                }
            }
        })
    }

    pub fn take_failure(&self) -> bool {
        self.failed.swap(false, Ordering::SeqCst)
    }

    /// Starts a write transaction that is rolled back unless committed.
    pub fn transaction(&self) -> Result<Transaction<'_>> {
        self.run(|c| c.execute_batch("BEGIN IMMEDIATE"))?;
        Ok(Transaction {
            db: self,
            open: true,
        })
    }

    pub fn get(&self, key: &str) -> rusqlite::Result<Option<Vec<u8>>> {
        self.run(|c| {
            c.query_row("SELECT value FROM kv WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()
        })
    }

    pub fn set(&self, key: &str, value: &[u8]) -> rusqlite::Result<()> {
        self.run(|c| {
            c.execute(
                "INSERT INTO kv (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = ?2",
                (key, value),
            )
        })?;
        Ok(())
    }

    /// Removes the keys and the registration of a device that is no longer
    /// linked, and keeps what the user can still read: chats, messages, who
    /// uses Flim, and the block list. The account stays until a new link
    /// replaces it (decision 009).
    pub fn erase_protocol(&self) -> Result<()> {
        self.atomically(|c| {
            for table in [
                "sessions",
                "identities",
                "pre_keys",
                "signed_pre_keys",
                "kyber_pre_keys",
                "base_keys_seen",
                "sender_keys",
            ] {
                c.execute(&format!("DELETE FROM {table}"), [])?;
            }
            c.execute("DELETE FROM kv WHERE key = 'account_entropy_pool'", [])?;
            c.execute_batch(
                "UPDATE pre_key_metadata SET last_pre_key_id = 0, last_signed_pre_key_id = 0,
                 last_kyber_pre_key_id = 0, active_signed_pre_key_id = NULL,
                 active_kyber_pre_key_id = NULL, rotated_at = NULL",
            )
        })?;
        Ok(())
    }

    /// Empties every table, for unlinking and for a fresh link. Only what is
    /// needed to leave the relay stays, until that has been done (decision 009).
    pub fn erase(&self) -> Result<()> {
        self.atomically(|c| {
            c.execute(
                "DELETE FROM kv WHERE key NOT IN (?1, ?2)",
                [crate::doorbell::RELAY, crate::doorbell::LEAVING],
            )?;
            for table in [
                "sessions",
                "identities",
                "pre_keys",
                "signed_pre_keys",
                "kyber_pre_keys",
                "base_keys_seen",
                "sender_keys",
                "chats",
                "messages",
                "reactions",
                "waiting_changes",
                "unsent_reads",
                "drafts",
                "verified",
                "contacts",
                "storage_records",
                "found_people",
                "number_ids",
                "ringing",
                "typing",
                "notices",
                "doorbell_tokens",
                "peer_tokens",
                "field_sent",
                "briefs",
                "automatic_answers",
                "group_state",
                "flim_peers",
                "blocked",
            ] {
                c.execute(&format!("DELETE FROM {table}"), [])?;
            }
            c.execute_batch(
                "UPDATE pre_key_metadata SET last_pre_key_id = 0, last_signed_pre_key_id = 0,
                 last_kyber_pre_key_id = 0, active_signed_pre_key_id = NULL,
                 active_kyber_pre_key_id = NULL, rotated_at = NULL",
            )
        })?;
        Ok(())
    }
}

fn migrate(connection: &Connection) -> Result<()> {
    let version = |c: &Connection| c.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0));
    if version(connection)? == SCHEMA_VERSION {
        return Ok(());
    }
    // Two processes may open a new database at once.
    connection.execute_batch("BEGIN IMMEDIATE")?;
    match version(connection)? {
        0 => connection.execute_batch(SCHEMA)?,
        SCHEMA_VERSION => {}
        _ => {
            connection.execute_batch("ROLLBACK")?;
            return Err(Error::Invalid("database from a newer Flim"));
        }
    }
    connection.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}; COMMIT"))?;
    Ok(())
}

pub struct Transaction<'a> {
    db: &'a Db,
    open: bool,
}

impl Transaction<'_> {
    pub fn commit(mut self) -> Result<()> {
        self.db.run(|c| c.execute_batch("COMMIT"))?;
        self.open = false;
        Ok(())
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if self.open {
            // Nothing is left to do if this fails: SQLite rolls back by itself.
            let _ = self.db.lock().execute_batch("ROLLBACK");
        }
    }
}
