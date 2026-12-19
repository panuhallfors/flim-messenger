// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The present state, in PostgreSQL. Nothing is kept of a ring.

use deadpool_postgres::Pool;
use sha2::{Digest, Sha256};

use crate::push::Service;

#[derive(Debug)]
pub struct Error(pub String);

impl<E: std::fmt::Display> From<E> for Error {
    fn from(error: E) -> Self {
        Self(error.to_string())
    }
}

type Result<T> = std::result::Result<T, Error>;

#[derive(Clone)]
pub struct Store {
    pool: Pool,
}

pub fn hash(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

/// Where a ring goes.
pub struct Target {
    pub registration_id: i64,
    pub service: Service,
    pub push_address: String,
}

impl Store {
    pub async fn new(pool: Pool) -> Result<Self> {
        let store = Self { pool };
        let client = store.pool.get().await?;
        client.batch_execute(include_str!("schema.sql")).await?;
        Ok(store)
    }

    pub async fn register(&self, credential: &[u8], address: &str, service: Service) -> Result<()> {
        self.pool
            .get()
            .await?
            .execute(
                "INSERT INTO registrations (credential, push_address, service) VALUES ($1, $2, $3)",
                &[&hash(credential), &address, &service.name()],
            )
            .await?;
        Ok(())
    }

    /// The registration a credential belongs to, if the relay still knows it.
    pub async fn registration(&self, credential: &[u8]) -> Result<Option<i64>> {
        Ok(self
            .pool
            .get()
            .await?
            .query_opt(
                "SELECT id FROM registrations WHERE credential = $1",
                &[&hash(credential)],
            )
            .await?
            .map(|row| row.get(0)))
    }

    pub async fn update_address(&self, id: i64, address: &str, service: Service) -> Result<()> {
        self.pool
            .get()
            .await?
            .execute(
                "UPDATE registrations SET push_address = $2, service = $3 WHERE id = $1",
                &[&id, &address, &service.name()],
            )
            .await?;
        Ok(())
    }

    /// Erases a registration and, with it, its tokens.
    pub async fn remove(&self, id: i64) -> Result<()> {
        self.pool
            .get()
            .await?
            .execute("DELETE FROM registrations WHERE id = $1", &[&id])
            .await?;
        Ok(())
    }

    /// Adds a token's hash, or changes when it starts. A token belongs to one
    /// registration: asking for one that another holds changes nothing.
    pub async fn add_token(&self, id: i64, token_hash: &[u8], start_at: i64) -> Result<bool> {
        let done = self
            .pool
            .get()
            .await?
            .execute(
                "INSERT INTO tokens (hash, registration_id, start_at) VALUES ($1, $2, $3)
                 ON CONFLICT (hash) DO UPDATE SET start_at = $3 WHERE tokens.registration_id = $2",
                &[&token_hash, &id, &start_at],
            )
            .await?;
        Ok(done == 1)
    }

    pub async fn remove_token(&self, id: i64, token_hash: &[u8]) -> Result<()> {
        self.pool
            .get()
            .await?
            .execute(
                "DELETE FROM tokens WHERE hash = $1 AND registration_id = $2",
                &[&token_hash, &id],
            )
            .await?;
        Ok(())
    }

    /// Where to ring for a token, if it is known and has started.
    pub async fn target(&self, token_hash: &[u8], now: i64) -> Result<Option<Target>> {
        Ok(self
            .pool
            .get()
            .await?
            .query_opt(
                "SELECT r.id, r.service, r.push_address FROM tokens t
                 JOIN registrations r ON r.id = t.registration_id
                 WHERE t.hash = $1 AND t.start_at <= $2",
                &[&token_hash, &now],
            )
            .await?
            .and_then(|row| {
                Some(Target {
                    registration_id: row.get(0),
                    service: Service::from_name(row.get(1))?,
                    push_address: row.get(2),
                })
            }))
    }

    /// Counts something for the whole service.
    pub async fn count(&self, name: &str) -> Result<()> {
        self.pool
            .get()
            .await?
            .execute(
                "INSERT INTO totals (name, value) VALUES ($1, 1)
                 ON CONFLICT (name) DO UPDATE SET value = totals.value + 1",
                &[&name],
            )
            .await?;
        Ok(())
    }

    pub async fn totals(&self) -> Result<Vec<(String, i64)>> {
        Ok(self
            .pool
            .get()
            .await?
            .query("SELECT name, value FROM totals ORDER BY name", &[])
            .await?
            .into_iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect())
    }
}
