-- An endpoint's delivery.
-- $1 the delivery, $2 the endpoint.
-- The returned columns are those `delivery_row` reads, the same in every
-- statement of webhooks/ that returns a delivery: keep them identical.
SELECT id, endpoint_id, tenant_id, event_id, sequence, event_type,
  status, attempts, next_attempt_at, give_up_at, last_attempt_at, last_status, last_error,
  last_duration_ms, created_at
FROM wa_server_webhook_deliveries
WHERE id = $1 AND endpoint_id = $2
