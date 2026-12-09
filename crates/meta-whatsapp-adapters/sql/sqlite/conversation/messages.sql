-- A conversation's history, newest first by `(ts, id)`: the first page.
-- ?1 phone_number_id, ?2 contact, ?3 limit.
-- The column list is the one `message_from_row` reads: identical in
-- messages.sql, messages_before.sql and message.sql.
SELECT id, phone_number_id, contact, direction, kind_utf8, text_utf8,
  payload_json, status, ts, status_at, error_json
FROM {prefix}messages
WHERE phone_number_id = ?1 AND contact = ?2
ORDER BY ts DESC, id DESC LIMIT ?3
