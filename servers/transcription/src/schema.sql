-- Copyright 2026 Panu Hällfors
-- SPDX-License-Identifier: AGPL-3.0-only
--
-- Only the hashes of invitation codes (decision 027): not the codes, no email
-- addresses, no sessions, nothing about a brief.

CREATE TABLE IF NOT EXISTS codes (
  hash BYTEA PRIMARY KEY,
  -- What the operator uses to revoke or remove it. It cannot be used as a code.
  id TEXT NOT NULL UNIQUE,
  revoked BOOLEAN NOT NULL DEFAULT FALSE
);
