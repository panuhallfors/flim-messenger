-- Copyright 2026 Panu Hällfors
-- SPDX-License-Identifier: AGPL-3.0-only
-- The protocol tables follow presage-store-sqlite (AGPL-3.0), which follows Whisperfish.

CREATE TABLE kv (key TEXT PRIMARY KEY, value BLOB NOT NULL) WITHOUT ROWID;

CREATE TABLE sessions (
  identity TEXT NOT NULL CHECK (identity IN ('aci', 'pni')),
  address TEXT NOT NULL,
  device_id INTEGER NOT NULL,
  record BLOB NOT NULL,
  PRIMARY KEY (identity, address, device_id)
) WITHOUT ROWID;

CREATE TABLE identities (
  identity TEXT NOT NULL CHECK (identity IN ('aci', 'pni')),
  address TEXT NOT NULL,
  record BLOB NOT NULL,
  PRIMARY KEY (identity, address)
) WITHOUT ROWID;

CREATE TABLE pre_keys (
  identity TEXT NOT NULL CHECK (identity IN ('aci', 'pni')),
  id INTEGER NOT NULL,
  record BLOB NOT NULL,
  stale_at INTEGER,
  PRIMARY KEY (identity, id)
) WITHOUT ROWID;

CREATE TABLE signed_pre_keys (
  identity TEXT NOT NULL CHECK (identity IN ('aci', 'pni')),
  id INTEGER NOT NULL,
  record BLOB NOT NULL,
  PRIMARY KEY (identity, id)
) WITHOUT ROWID;

CREATE TABLE kyber_pre_keys (
  identity TEXT NOT NULL CHECK (identity IN ('aci', 'pni')),
  id INTEGER NOT NULL,
  record BLOB NOT NULL,
  last_resort INTEGER NOT NULL DEFAULT 0,
  stale_at INTEGER,
  PRIMARY KEY (identity, id)
) WITHOUT ROWID;

-- A last-resort key may be used again, but never with the same base key.
CREATE TABLE base_keys_seen (
  identity TEXT NOT NULL,
  kyber_pre_key_id INTEGER NOT NULL,
  signed_pre_key_id INTEGER NOT NULL,
  base_key BLOB NOT NULL,
  PRIMARY KEY (identity, kyber_pre_key_id, signed_pre_key_id, base_key)
) WITHOUT ROWID;

CREATE TABLE sender_keys (
  identity TEXT NOT NULL CHECK (identity IN ('aci', 'pni')),
  address TEXT NOT NULL,
  device_id INTEGER NOT NULL,
  distribution_id TEXT NOT NULL,
  record BLOB NOT NULL,
  PRIMARY KEY (identity, address, device_id, distribution_id)
) WITHOUT ROWID;

CREATE TABLE pre_key_metadata (
  identity TEXT PRIMARY KEY CHECK (identity IN ('aci', 'pni')),
  last_pre_key_id INTEGER NOT NULL DEFAULT 0,
  last_signed_pre_key_id INTEGER NOT NULL DEFAULT 0,
  last_kyber_pre_key_id INTEGER NOT NULL DEFAULT 0,
  active_signed_pre_key_id INTEGER,
  active_kyber_pre_key_id INTEGER,
  rotated_at INTEGER
) WITHOUT ROWID;
INSERT INTO pre_key_metadata (identity) VALUES ('aci'), ('pni');

-- A chat is 'c:<service id>' or 'g:<group master key in hex>'.
CREATE TABLE chats (
  id TEXT PRIMARY KEY,
  expire_timer INTEGER NOT NULL DEFAULT 0,
  expire_timer_version INTEGER NOT NULL DEFAULT 1
) WITHOUT ROWID;

-- The primary key is what recognises a message seen twice.
CREATE TABLE messages (
  chat_id TEXT NOT NULL,
  sender TEXT NOT NULL,
  sent_at INTEGER NOT NULL,
  outgoing INTEGER NOT NULL,
  kind INTEGER NOT NULL,
  body TEXT NOT NULL,
  -- Disappearing messages (decision 009): the timer in seconds, and when it
  -- started in milliseconds. A received message's timer starts when it is read.
  expires_in INTEGER NOT NULL DEFAULT 0,
  expire_start INTEGER,
  PRIMARY KEY (chat_id, sender, sent_at)
);
CREATE INDEX messages_by_time ON messages (sent_at);
CREATE INDEX messages_by_expiry ON messages (expire_start + expires_in * 1000)
  WHERE expire_start IS NOT NULL;

CREATE TABLE flim_peers (
  service_id TEXT PRIMARY KEY,
  last_seen INTEGER NOT NULL,
  doorbell_token BLOB
) WITHOUT ROWID;

-- The account's block list, as the main device last sent it or Flim changed it.
CREATE TABLE blocked (
  kind TEXT NOT NULL CHECK (kind IN ('aci', 'group', 'number')),
  value TEXT NOT NULL,
  PRIMARY KEY (kind, value)
) WITHOUT ROWID;
