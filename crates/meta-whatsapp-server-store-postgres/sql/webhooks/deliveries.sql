-- A page of an endpoint's deliveries, newest first (id order, descending).
-- $1 the endpoint, $2 the cursor (the last delivery id of the page
-- before, NULL for the first), $3 the limit (one more than the page).
-- The returned columns are those `delivery_row` reads, the same in every
-- statement of webhooks/ that returns a delivery: keep them identical.
SELECT id, endpoint_id, tenant_id, event_id, sequence, event_type,
  status, attempts, next_attempt_at, give_up_at, last_attempt_at, last_status, last_error,
  last_duration_ms, created_at
FROM wa_server_webhook_deliveries
WHERE endpoint_id = $1 AND ($2::text IS NULL OR id < $2)
ORDER BY id DESC LIMIT $3
