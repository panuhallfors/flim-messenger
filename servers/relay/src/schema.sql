-- Copyright 2026 Panu Hällfors
-- SPDX-License-Identifier: AGPL-3.0-only
--
-- Only the present state (decision 022): no record of rings, no times of use,
-- no source addresses. A removed item is deleted at once.

CREATE TABLE IF NOT EXISTS registrations (
  id BIGSERIAL PRIMARY KEY,
  -- The hash of the credential the app holds.
  credential BYTEA NOT NULL UNIQUE,
  push_address TEXT NOT NULL,
  -- 'apns', 'apns_sandbox' or 'fcm'
  service TEXT NOT NULL CHECK (service IN ('apns', 'apns_sandbox', 'fcm'))
);

CREATE TABLE IF NOT EXISTS tokens (
  hash BYTEA PRIMARY KEY,
  registration_id BIGINT NOT NULL REFERENCES registrations (id) ON DELETE CASCADE,
  -- Milliseconds since 1970: the token works from then on. 0 = at once.
  start_at BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS tokens_by_registration ON tokens (registration_id);

-- Totals for the whole service, nothing finer.
CREATE TABLE IF NOT EXISTS totals (
  name TEXT PRIMARY KEY,
  value BIGINT NOT NULL DEFAULT 0
);
