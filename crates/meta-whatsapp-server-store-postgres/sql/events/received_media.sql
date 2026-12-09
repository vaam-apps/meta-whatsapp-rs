-- The rows that record a media id as received (roadmap M2e), newest
-- first: every stream's, the operator-only ones included, by the partial
-- index `wa_server_events_media_idx` on `(media_id, created_at)`, never a
-- scan of the rows' data.
-- $1 the media id, $2 the limit.
SELECT tenant_id, phone_number_id, created_at FROM wa_server_events
WHERE media_id = $1 ORDER BY created_at DESC LIMIT $2
