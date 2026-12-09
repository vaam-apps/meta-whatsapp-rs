-- A tenant added to an endpoint's set starts at the cursor given; one that
-- does not exist (deleted meanwhile) is left out, never created, and one
-- already in the set keeps its cursor.
-- $1 the endpoint, $2 the tenant, $3 its cursor.
INSERT INTO wa_server_webhook_endpoint_tenants (endpoint_id, tenant_id, cursor)
SELECT $1, t.id, $3 FROM wa_server_tenants t WHERE t.id = $2
ON CONFLICT (endpoint_id, tenant_id) DO NOTHING
