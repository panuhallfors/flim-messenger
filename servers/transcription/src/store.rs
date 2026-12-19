// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

//! The hashes of invitation codes, in PostgreSQL.

use deadpool_postgres::Pool;
use flim_brief::wire::CodeState;
use rand::RngCore;
use sha2::{Digest, Sha256};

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

pub fn hash(code: &str) -> Vec<u8> {
    Sha256::digest(code.as_bytes()).to_vec()
}

fn random_text(bytes: usize) -> String {
    let mut data = vec![0_u8; bytes];
    rand::rng().fill_bytes(&mut data);
    data.iter().map(|b| format!("{b:02x}")).collect()
}

impl Store {
    pub async fn new(pool: Pool) -> Result<Self> {
        let store = Self { pool };
        store
            .pool
            .get()
            .await?
            .batch_execute(include_str!("schema.sql"))
            .await?;
        Ok(store)
    }

    pub async fn state(&self, code: &str) -> Result<CodeState> {
        let row = self
            .pool
            .get()
            .await?
            .query_opt("SELECT revoked FROM codes WHERE hash = $1", &[&hash(code)])
            .await?;
        Ok(match row {
            None => CodeState::Unknown,
            Some(row) if row.get::<_, bool>(0) => CodeState::Revoked,
            Some(_) => CodeState::Valid,
        })
    }

    /// A new code and the id that revokes or removes it. The code is returned
    /// once; only its hash is kept.
    pub async fn generate(&self) -> Result<(String, String)> {
        let code = random_text(32);
        let id = random_text(6);
        self.pool
            .get()
            .await?
            .execute(
                "INSERT INTO codes (hash, id) VALUES ($1, $2)",
                &[&hash(&code), &id],
            )
            .await?;
        Ok((code, id))
    }

    /// Whether a code with this id was there.
    pub async fn revoke(&self, id: &str) -> Result<bool> {
        Ok(self
            .pool
            .get()
            .await?
            .execute("UPDATE codes SET revoked = TRUE WHERE id = $1", &[&id])
            .await?
            > 0)
    }

    pub async fn remove(&self, id: &str) -> Result<bool> {
        Ok(self
            .pool
            .get()
            .await?
            .execute("DELETE FROM codes WHERE id = $1", &[&id])
            .await?
            > 0)
    }
}
