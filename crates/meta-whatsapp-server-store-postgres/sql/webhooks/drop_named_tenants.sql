-- A change of an endpoint's set of named tenants, first step: a tenant
-- left out stops, its row first (a fan-out holding it finishes before
-- this goes on), then its pending deliveries (`drop_pending_deliveries.sql`).
-- $1 the endpoint, $2 the tenants it keeps (text[]).
DELETE FROM wa_server_webhook_endpoint_tenants
WHERE endpoint_id = $1 AND NOT (tenant_id = ANY($2))
