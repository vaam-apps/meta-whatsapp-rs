-- `PostgresConversationStore::window_events`, the first page: a
-- conversation's window events, newest first by `(ts, id)`.
-- $1 business number, $2 contact, $3 limit.
--
-- The column list is written out in `window_events.sql` and
-- `window_events_before.sql`: keep them identical.
SELECT phone_number_id, id, contact, kind, ts FROM {prefix}window_events
WHERE phone_number_id = $1 AND contact = $2
ORDER BY ts DESC, id DESC LIMIT $3
