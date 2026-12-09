-- `PostgresConversationStore::append_synced`: record a batch of synced
-- history (coexistence) in one statement; returns the ids inserted.
-- $1 ids, $2 business numbers, $3 contacts, $4 directions (text[]), $5 kinds,
-- $6 texts (bytea[], UTF-8 bytes; NULL elements for none), $7 payloads
-- (json[], from JSON text), $8 statuses (text[]), $9 timestamps, $10 status
-- times (timestamptz[]), $11 errors (json[]), $12 senders (text[]): one
-- element per message, the same index in every array.
--
-- Its rows are read under the number lock of each of the batch's numbers,
-- taken shared, in order, before the first is inserted (`input` waits for
-- `lock`). Duplicates within the batch are dropped (the first of each id
-- wins), the insert is `ON CONFLICT (id) DO NOTHING`, and each touched
-- conversation's summary is upserted once from its newest inserted row,
-- without the inbound effects (`last_inbound_at`, `unread`). The summaries
-- are upserted in key order (`latest`'s), the order the purge and the trim
-- lock them in, so they never deadlock with it.
--
-- The "newest message" comparison is `append.sql`'s, written out (see there).
WITH lock AS MATERIALIZED (
  SELECT pg_advisory_xact_lock_shared('{prefix}messages'::regclass::oid::int4, hashtext(number))
  FROM unnest($2::text[]) AS number GROUP BY number ORDER BY number
), input AS (
  SELECT DISTINCT ON (id) * FROM UNNEST($1::text[], $2::text[], $3::text[],
    $4::text[], $5::bytea[], $6::bytea[], $7::json[], $8::text[],
    $9::timestamptz[], $10::timestamptz[], $11::json[], $12::text[])
    WITH ORDINALITY AS t(id, phone_number_id, contact, direction, kind_utf8, text_utf8,
      payload_json, status, ts, status_at, error_json, sender, n)
  WHERE (SELECT count(*) FROM lock) >= 0
  ORDER BY id, n
), inserted AS (
  INSERT INTO {prefix}messages (id, phone_number_id, contact, direction, kind_utf8, text_utf8,
    payload_json, status, ts, status_at, error_json, sender)
  SELECT id, phone_number_id, contact, direction, kind_utf8, text_utf8,
    payload_json, status, ts, status_at, error_json, sender FROM input
  ON CONFLICT (id) DO NOTHING
  RETURNING id, phone_number_id, contact, text_utf8, ts
), latest AS (
  SELECT DISTINCT ON (phone_number_id, contact) phone_number_id, contact, ts, id, text_utf8
  FROM inserted
  ORDER BY phone_number_id, contact, ts DESC, id COLLATE "C" DESC
), summary AS (
  INSERT INTO {prefix}conversations AS c
    (phone_number_id, contact, last_message_at, last_message_id, last_text_utf8,
     last_inbound_at, unread)
  SELECT phone_number_id, contact, ts, id, text_utf8, NULL, 0 FROM latest
  ON CONFLICT (phone_number_id, contact) DO UPDATE SET
    last_message_at = CASE
      WHEN (EXCLUDED.last_message_at, EXCLUDED.last_message_id) > (c.last_message_at, c.last_message_id)
      THEN EXCLUDED.last_message_at ELSE c.last_message_at END,
    last_message_id = CASE
      WHEN (EXCLUDED.last_message_at, EXCLUDED.last_message_id) > (c.last_message_at, c.last_message_id)
      THEN EXCLUDED.last_message_id ELSE c.last_message_id END,
    last_text_utf8 = CASE
      WHEN (EXCLUDED.last_message_at, EXCLUDED.last_message_id) > (c.last_message_at, c.last_message_id)
      THEN EXCLUDED.last_text_utf8 ELSE c.last_text_utf8 END
)
SELECT id FROM inserted
