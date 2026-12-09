-- `PostgresConversationStore::message`: one message of one business number.
-- $1 id, $2 business number.
--
-- It matches `id` and `phone_number_id`, so it finds a message whether ids
-- are unique per store (the primary key today) or per number
-- (`OPEN_QUESTIONS.md` #33), and never another number's. The column list is
-- `messages.sql`'s, written out (see there).
SELECT id, phone_number_id, contact, direction, kind_utf8, text_utf8,
  payload_json, status, ts, status_at, error_json
FROM {prefix}messages WHERE id = $1 AND phone_number_id = $2
