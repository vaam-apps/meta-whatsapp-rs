-- `PostgresConversationStore::messages`, a later page: a conversation's
-- messages before the cursor `($4, $5)`, newest first by `(ts, id)`.
-- $1 business number, $2 contact, $3 limit, $4 the cursor's timestamp, $5 its
-- message id.
--
-- The column list is `messages.sql`'s, written out (see there).
SELECT id, phone_number_id, contact, direction, kind_utf8, text_utf8,
  payload_json, status, ts, status_at, error_json
FROM {prefix}messages
WHERE phone_number_id = $1 AND contact = $2 AND (ts, id) < ($4, $5)
ORDER BY ts DESC, id DESC LIMIT $3
