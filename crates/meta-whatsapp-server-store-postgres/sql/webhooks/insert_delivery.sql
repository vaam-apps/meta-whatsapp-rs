-- Record a delivery to a tenant's endpoint (a ping, or one event). The
-- tenant from the endpoint's own row: nothing for another's.
-- $1 the delivery id, $2 the endpoint, $3 the tenant, $4 the event id
-- (NULL for a ping), $5 its sequence, $6 its type, $7 the creation
-- time (also its first attempt's), $8 when to give up.
-- The returned columns are those `delivery_row` reads, the same in every
-- statement of webhooks/ that returns a delivery: keep them identical.
INSERT INTO wa_server_webhook_deliveries
(id, endpoint_id, tenant_id, event_id, sequence, event_type, status,
 next_attempt_at, give_up_at, created_at)
SELECT $1, e.id, e.tenant_id, $4, $5, $6, 'pending', $7, $8, $7
FROM wa_server_webhook_endpoints e WHERE e.id = $2 AND e.tenant_id = $3
RETURNING id, endpoint_id, tenant_id, event_id, sequence, event_type,
  status, attempts, next_attempt_at, give_up_at, last_attempt_at, last_status, last_error,
  last_duration_ms, created_at
