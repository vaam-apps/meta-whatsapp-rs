-- `PostgresConversationStore::messages`, the first page: a conversation's
-- newest messages, newest first by `(ts, id)`.
-- $1 business number, $2 contact, $3 limit.
--
-- The column list is written out in `messages.sql`, `messages_before.sql`
-- and `message.sql`: keep them identical (`message_from_row` reads them).
SELECT id, phone_number_id, contact, direction, kind_utf8, text_utf8,
  payload_json, status, ts, status_at, error_json
FROM {prefix}messages
WHERE phone_number_id = $1 AND contact = $2
ORDER BY ts DESC, id DESC LIMIT $3
