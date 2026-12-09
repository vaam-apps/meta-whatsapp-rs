-- `PostgresConversationStore::record_window_event`: store a window event
-- once; one row when it was new, none when its id was recorded already.
-- $1 business number, $2 the event's id, $3 contact, $4 kind
-- (`WindowEventKind::as_str`), $5 time.
INSERT INTO {prefix}window_events (phone_number_id, id, contact, kind, ts)
VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (phone_number_id, id) DO NOTHING
RETURNING 1 AS recorded
