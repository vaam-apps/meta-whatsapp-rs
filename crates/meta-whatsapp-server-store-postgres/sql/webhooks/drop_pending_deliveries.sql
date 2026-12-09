-- The pending event deliveries of the tenants an endpoint's set left out
-- (after `drop_named_tenants.sql`).
-- $1 the endpoint, $2 the tenants it keeps (text[]).
DELETE FROM wa_server_webhook_deliveries
WHERE endpoint_id = $1 AND status = 'pending' AND event_id IS NOT NULL
  AND NOT (tenant_id = ANY($2))
