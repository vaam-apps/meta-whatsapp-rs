-- The named tenants of some endpoints, each with its cursor, in endpoint
-- then tenant order (`fill_tenants`).
-- $1 the endpoint ids (text[]).
SELECT endpoint_id, tenant_id, cursor FROM wa_server_webhook_endpoint_tenants
WHERE endpoint_id = ANY($1) ORDER BY endpoint_id, tenant_id
