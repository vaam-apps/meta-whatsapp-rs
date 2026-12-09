-- `PostgresConversationStore::revoke`, its first step: store the revoke's
-- tombstone, the history row alone; one row when it was stored, none when
-- the id is taken (the revoke then moves that message's status, with
-- `status_get.sql` and `status_swap.sql`).
-- $1 to $12 as in `append.sql`.
--
-- A tombstone never touches (nor creates) its conversation's summary, and
-- the primary key serializes it against a concurrent append of the message.
INSERT INTO {prefix}messages (id, phone_number_id, contact, direction, kind_utf8, text_utf8,
  payload_json, status, ts, status_at, error_json, sender)
VALUES ($1, $2, $3, $4, $5, $6, $7::json, $8, $9, $10, $11::json, $12)
ON CONFLICT (id) DO NOTHING
RETURNING 1 AS appended
