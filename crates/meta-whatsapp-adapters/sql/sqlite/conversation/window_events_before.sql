-- A conversation's window events, newest first by `(ts, id)`: the page
-- before a cursor.
-- ?1 phone_number_id, ?2 contact, ?3 limit, ?4 the cursor's ts (unix µs),
-- ?5 the cursor's id.
-- The column list is the one `window_event_from_row` reads: identical in
-- record_window_event.sql, window_events.sql and window_events_before.sql.
SELECT phone_number_id, id, contact, kind, ts FROM {prefix}window_events
WHERE phone_number_id = ?1 AND contact = ?2 AND (ts, id) < (?4, ?5)
ORDER BY ts DESC, id DESC LIMIT ?3
