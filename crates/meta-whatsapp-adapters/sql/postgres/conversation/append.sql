-- `PostgresConversationStore::append`: record a message and upsert its
-- conversation's summary, in one statement; one row when the message was
-- new, none when its id was taken (then nothing changes).
-- $1 id, $2 business number (phone_number_id), $3 contact, $4 direction,
-- $5 kind (UTF-8 bytes), $6 text (UTF-8 bytes) or NULL, $7 payload (JSON
-- text), $8 status, $9 timestamp, $10 status time or NULL, $11 error (JSON
-- text) or NULL, $12 sender (`StoredMessage::sender`) or NULL.
--
-- The content travels as bytes (`kind_utf8`, `text_utf8`: BYTEA) and as JSON
-- text cast to `json` (`payload_json`, `error_json`): neither Postgres `text`
-- nor `jsonb` can hold U+0000, and content keeps it.
--
-- The message is inserted from the row of `lock`, so the number lock (shared;
-- a stable identifier: the messages table's object id and `hashtext` of the
-- business number) is held before anything is written. The message insert
-- (`ON CONFLICT (id) DO NOTHING`) feeds the summary upsert through a
-- data-modifying CTE, so a duplicate id changes nothing and the summary can
-- never disagree with the history. An inbound message sets the summary's
-- `last_inbound_at` and counts as unread.
--
-- The summary's "newest message" is the max by `(ts, id)`, the order the
-- history pages in. That comparison is written out in `append.sql` and
-- `append_synced.sql`: keep them identical.
WITH lock AS MATERIALIZED (SELECT pg_advisory_xact_lock_shared('{prefix}messages'::regclass::oid::int4, hashtext($2))),
inserted AS (
  INSERT INTO {prefix}messages (id, phone_number_id, contact, direction, kind_utf8, text_utf8,
    payload_json, status, ts, status_at, error_json, sender)
  SELECT $1, $2, $3, $4, $5, $6, $7::json, $8, $9, $10, $11::json, $12 FROM lock
  ON CONFLICT (id) DO NOTHING
  RETURNING id, phone_number_id, contact, direction, text_utf8, ts
)
INSERT INTO {prefix}conversations AS c
  (phone_number_id, contact, last_message_at, last_message_id, last_text_utf8,
   last_inbound_at, unread)
SELECT phone_number_id, contact, ts, id, text_utf8,
  CASE WHEN direction = 'inbound' THEN ts END,
  CASE WHEN direction = 'inbound' THEN 1 ELSE 0 END
FROM inserted
ON CONFLICT (phone_number_id, contact) DO UPDATE SET
  last_message_at = CASE
    WHEN (EXCLUDED.last_message_at, EXCLUDED.last_message_id) > (c.last_message_at, c.last_message_id)
    THEN EXCLUDED.last_message_at ELSE c.last_message_at END,
  last_message_id = CASE
    WHEN (EXCLUDED.last_message_at, EXCLUDED.last_message_id) > (c.last_message_at, c.last_message_id)
    THEN EXCLUDED.last_message_id ELSE c.last_message_id END,
  last_text_utf8 = CASE
    WHEN (EXCLUDED.last_message_at, EXCLUDED.last_message_id) > (c.last_message_at, c.last_message_id)
    THEN EXCLUDED.last_text_utf8 ELSE c.last_text_utf8 END,
  last_inbound_at = GREATEST(c.last_inbound_at, EXCLUDED.last_inbound_at),
  unread = c.unread + EXCLUDED.unread
RETURNING 1 AS appended
