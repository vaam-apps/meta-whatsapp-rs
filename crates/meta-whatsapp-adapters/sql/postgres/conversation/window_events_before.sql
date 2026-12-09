-- `PostgresConversationStore::window_events`, a later page: the events before
-- the cursor `($4, $5)`, newest first by `(ts, id)`.
-- $1 business number, $2 contact, $3 limit, $4 the cursor's time, $5 its id.
--
-- The column list is `window_events.sql`'s, written out (see there).
SELECT phone_number_id, id, contact, kind, ts FROM {prefix}window_events
WHERE phone_number_id = $1 AND contact = $2 AND (ts, id) < ($4, $5)
ORDER BY ts DESC, id DESC LIMIT $3
