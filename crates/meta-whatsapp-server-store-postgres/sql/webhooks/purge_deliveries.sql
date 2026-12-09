-- Delete the settled deliveries last attempted (or, never attempted,
-- created) before a time.
-- $1 the cutoff.
DELETE FROM wa_server_webhook_deliveries
WHERE status <> 'pending' AND COALESCE(last_attempt_at, created_at) < $1
