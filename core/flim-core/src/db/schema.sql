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
  expire_timer_version INTEGER NOT NULL DEFAULT 1,
  -- When Note to Self first appeared, if this is it (decision 010).
  first_activity INTEGER,
  -- A message request is a chat that has not been accepted (decision 015).
  accepted INTEGER NOT NULL DEFAULT 0,
  -- What the user's Signal account says about the chat (decision 008).
  pinned INTEGER,
  muted_until INTEGER NOT NULL DEFAULT 0,
  archived INTEGER NOT NULL DEFAULT 0,
  marked_unread INTEGER NOT NULL DEFAULT 0,
  -- 1 for a group the account has, shown also without messages (decision 008);
  -- 0 when the user removed it here; NULL when not known.
  listed INTEGER
) WITHOUT ROWID;

-- A message is told apart by chat, sender and the time it was sent (the
-- unique index), which is what recognises one seen twice. A number is never
-- used again, because notices and the apps name a message by it.
CREATE TABLE messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  chat_id TEXT NOT NULL,
  sender TEXT NOT NULL,
  sent_at INTEGER NOT NULL,
  received_at INTEGER NOT NULL,
  outgoing INTEGER NOT NULL,
  -- 0 text, 1 one Flim cannot show (decision 013), 2 an event line, 3 a poll,
  -- 4 a contact card (decision 016)
  kind INTEGER NOT NULL,
  body TEXT NOT NULL,
  -- Disappearing messages (decision 009): the timer in seconds, and when it
  -- started in milliseconds. A received message's timer starts when it is read.
  expires_in INTEGER NOT NULL DEFAULT 0,
  expire_start INTEGER,
  -- Own messages: 0 sending, 1 sent, 2 delivered, 3 read, 4 failed.
  state INTEGER NOT NULL DEFAULT 1,
  quote_author TEXT,
  quote_sent_at INTEGER,
  quote_body TEXT,
  preview_url TEXT,
  preview_title TEXT,
  preview_description TEXT,
  -- Opened once, then gone (decision 016).
  view_once INTEGER NOT NULL DEFAULT 0,
  edited INTEGER NOT NULL DEFAULT 0,
  deleted INTEGER NOT NULL DEFAULT 0,
  -- Received messages: read here or on another device.
  read INTEGER NOT NULL DEFAULT 0,
  -- What arrived, kept so that a later version can show it (decision 013).
  original BLOB,
  UNIQUE (chat_id, sender, sent_at)
);
CREATE INDEX messages_by_time ON messages (sent_at);
CREATE INDEX messages_by_chat ON messages (chat_id, sent_at);
CREATE INDEX messages_by_expiry ON messages (expire_start + expires_in * 1000)
  WHERE expire_start IS NOT NULL;

-- People whose safety number the user has compared. `changed` is set when
-- their key was replaced after that.
CREATE TABLE verified (
  address TEXT PRIMARY KEY,
  record BLOB NOT NULL,
  changed INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

-- What is known of each group (decision 014): its state as the last fetch
-- gave it, and the newest revision any message has named.
CREATE TABLE group_state (
  chat_id TEXT PRIMARY KEY,
  known_revision INTEGER NOT NULL DEFAULT 0,
  state TEXT
) WITHOUT ROWID;

-- The user's contacts from the account's storage (decisions 008 and 010).
-- Everyone it names has a name here; New chat shows those that are `listed`.
CREATE TABLE contacts (
  id TEXT PRIMARY KEY,
  name TEXT,
  number TEXT,
  listed INTEGER NOT NULL DEFAULT 1
) WITHOUT ROWID;

-- People looked up by username or phone number (decision 010), whom the
-- account's storage may not name yet.
CREATE TABLE found_people (
  id TEXT PRIMARY KEY,
  name TEXT,
  number TEXT
) WITHOUT ROWID;

-- Which account a phone number's identifier turned out to be (decision 010).
CREATE TABLE number_ids (number_id TEXT PRIMARY KEY, account TEXT NOT NULL) WITHOUT ROWID;

-- The records of the account's storage, as read (decision 008).
CREATE TABLE storage_records (id BLOB PRIMARY KEY, record BLOB NOT NULL) WITHOUT ROWID;

-- Calls that ring now (decision 018).
CREATE TABLE ringing (
  call_id INTEGER PRIMARY KEY,
  chat_id TEXT NOT NULL,
  kind INTEGER NOT NULL,
  since INTEGER NOT NULL
);

-- Who is typing, for a few seconds (decision 019).
CREATE TABLE typing (
  chat_id TEXT NOT NULL,
  sender TEXT NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (chat_id, sender)
) WITHOUT ROWID;

-- What deserves a notification, written with what it is about (decision 020).
-- state 0 waiting to be judged, 1 shown.
CREATE TABLE notices (
  key TEXT PRIMARY KEY,
  kind INTEGER NOT NULL,
  chat_id TEXT NOT NULL,
  message_id INTEGER,
  emoji TEXT,
  at INTEGER NOT NULL,
  state INTEGER NOT NULL
) WITHOUT ROWID;

-- Search over what the messages say. The text is only here, on the phone.
CREATE VIRTUAL TABLE message_search USING fts5(
  body, content = 'messages', content_rowid = 'id',
  tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER message_search_insert AFTER INSERT ON messages BEGIN
  INSERT INTO message_search (rowid, body) VALUES (new.id, new.body);
END;
CREATE TRIGGER message_search_delete AFTER DELETE ON messages BEGIN
  INSERT INTO message_search (message_search, rowid, body) VALUES ('delete', old.id, old.body);
END;
CREATE TRIGGER message_search_update AFTER UPDATE OF body ON messages BEGIN
  INSERT INTO message_search (message_search, rowid, body) VALUES ('delete', old.id, old.body);
  INSERT INTO message_search (rowid, body) VALUES (new.id, new.body);
END;

-- Photos, videos, files and voice messages of a message (decisions 016, 017).
CREATE TABLE attachments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  message_id INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  content_type TEXT NOT NULL,
  file_name TEXT,
  size INTEGER NOT NULL DEFAULT 0,
  -- Signal's flags: 1 voice message, 2 borderless, 8 GIF.
  flags INTEGER NOT NULL DEFAULT 0,
  width INTEGER,
  height INTEGER,
  caption TEXT,
  -- What to fetch it with, until it has been fetched or if it was sent here.
  pointer BLOB,
  -- The file's name in the files folder, once it is on the phone.
  path TEXT,
  -- The key that file alone is encrypted with (decision 009).
  key BLOB,
  -- 0 waiting to be fetched or uploaded, 1 on the phone, 2 failed.
  state INTEGER NOT NULL DEFAULT 0,
  played INTEGER NOT NULL DEFAULT 0,
  -- Sent from this phone, not from another device of the user's.
  made_here INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX attachments_by_message ON attachments (message_id, position);

-- One reaction for each person and message. They may arrive before the message.
CREATE TABLE reactions (
  chat_id TEXT NOT NULL,
  target_author TEXT NOT NULL,
  target_sent_at INTEGER NOT NULL,
  reactor TEXT NOT NULL,
  emoji TEXT NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (chat_id, target_author, target_sent_at, reactor)
) WITHOUT ROWID;

-- The earlier texts of an edited message, oldest first.
CREATE TABLE edit_history (
  message_id INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  version INTEGER NOT NULL,
  body TEXT NOT NULL,
  PRIMARY KEY (message_id, version)
) WITHOUT ROWID;

-- Who has had or read one of the user's messages: 2 delivered, 3 read.
CREATE TABLE receipts (
  message_id INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  recipient TEXT NOT NULL,
  kind INTEGER NOT NULL,
  at INTEGER NOT NULL,
  PRIMARY KEY (message_id, recipient)
) WITHOUT ROWID;

-- What was read here and the user's other devices have not been told yet.
CREATE TABLE unsent_reads (
  chat_id TEXT NOT NULL,
  sender TEXT NOT NULL,
  sent_at INTEGER NOT NULL,
  PRIMARY KEY (chat_id, sender, sent_at)
) WITHOUT ROWID;

-- What was deleted here for the user only, and their other devices have not
-- been told yet. An empty sender means the whole chat (decision 012).
CREATE TABLE unsent_deletes (
  chat_id TEXT NOT NULL,
  sender TEXT NOT NULL,
  sent_at INTEGER NOT NULL,
  PRIMARY KEY (chat_id, sender, sent_at)
) WITHOUT ROWID;

-- Polls and contact cards are messages of their own kind (decision 016). The
-- question or the name is the message's body.
CREATE TABLE polls (
  message_id INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
  allow_multiple INTEGER NOT NULL,
  closed INTEGER NOT NULL DEFAULT 0,
  -- The choices, as a JSON list of texts.
  options TEXT NOT NULL
);
-- Each person's latest vote: the choices as a JSON list of positions, and the
-- number of their votes so far, so that an older one arriving late is ignored.
CREATE TABLE poll_votes (
  message_id INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  voter TEXT NOT NULL,
  vote_count INTEGER NOT NULL,
  indexes TEXT NOT NULL,
  PRIMARY KEY (message_id, voter)
) WITHOUT ROWID;
CREATE TABLE shared_contacts (
  message_id INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
  -- A JSON card.
  card TEXT NOT NULL
);

-- The profile keys people send with their messages. Adding someone to a group
-- needs the key; someone whose key is not known is invited instead
-- (decision 014).
CREATE TABLE profile_keys (
  service_id TEXT PRIMARY KEY,
  key BLOB NOT NULL
) WITHOUT ROWID;

-- An edit, a deletion or a poll vote that arrived before its message (0 edit,
-- 1 delete, 2 vote). `voter` is who cast the vote.
CREATE TABLE waiting_changes (
  chat_id TEXT NOT NULL,
  target_author TEXT NOT NULL,
  target_sent_at INTEGER NOT NULL,
  kind INTEGER NOT NULL,
  payload BLOB NOT NULL,
  at INTEGER NOT NULL,
  voter TEXT
);

-- What the user has begun to write, for each chat, on this device only.
CREATE TABLE drafts (chat_id TEXT PRIMARY KEY, body TEXT NOT NULL) WITHOUT ROWID;

CREATE TABLE flim_peers (
  service_id TEXT PRIMARY KEY,
  last_seen INTEGER NOT NULL
) WITHOUT ROWID;

-- The doorbell (decision 022). The tokens this device made, one for each chat:
-- state 0 to set at the relay, 1 there, 2 to remove and forget, 3 to remove
-- (muted for good), 4 muted and not there. start_at is when it starts to work.
CREATE TABLE doorbell_tokens (
  chat_id TEXT PRIMARY KEY,
  token BLOB NOT NULL,
  state INTEGER NOT NULL,
  start_at INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

-- Title, summary and transcript of a voice message, named by chat, sender and
-- time (decision 023). state: 0 expected from the sender, 1 none coming,
-- 2 a method is working, 3 ready, 4 failed. The row may arrive before the
-- voice message.
CREATE TABLE briefs (
  chat_id TEXT NOT NULL,
  sender TEXT NOT NULL,
  sent_at INTEGER NOT NULL,
  state INTEGER NOT NULL,
  title TEXT,
  summary TEXT,
  transcript TEXT,
  made_here INTEGER NOT NULL DEFAULT 0,
  failure INTEGER,
  server_at INTEGER NOT NULL DEFAULT 0,
  seen_at INTEGER NOT NULL DEFAULT 0,
  shared_hidden INTEGER NOT NULL DEFAULT 0,
  shared_visible INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (chat_id, sender, sent_at)
) WITHOUT ROWID;

-- A brief never outlives its voice message: removed, deleted for everyone or expired.
CREATE TRIGGER briefs_follow_removal AFTER DELETE ON messages BEGIN
  DELETE FROM briefs WHERE chat_id = old.chat_id AND sender = old.sender AND sent_at = old.sent_at;
END;
CREATE TRIGGER briefs_follow_deletion AFTER UPDATE OF deleted ON messages WHEN new.deleted = 1 BEGIN
  DELETE FROM briefs WHERE chat_id = new.chat_id AND sender = new.sender AND sent_at = new.sent_at;
END;

-- When this Flim last sent the field in a chat, and the answers waiting to go
-- (decision 021).
CREATE TABLE field_sent (chat_id TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
CREATE TABLE automatic_answers (
  chat_id TEXT PRIMARY KEY,
  queued_at INTEGER NOT NULL,
  due INTEGER NOT NULL
) WITHOUT ROWID;

-- The tokens other people gave us, for each chat and person.
CREATE TABLE peer_tokens (
  chat_id TEXT NOT NULL,
  person TEXT NOT NULL,
  token BLOB NOT NULL,
  PRIMARY KEY (chat_id, person)
) WITHOUT ROWID;

-- The account's block list, as the main device last sent it or Flim changed it.
CREATE TABLE blocked (
  kind TEXT NOT NULL CHECK (kind IN ('aci', 'group', 'number')),
  value TEXT NOT NULL,
  PRIMARY KEY (kind, value)
) WITHOUT ROWID;
