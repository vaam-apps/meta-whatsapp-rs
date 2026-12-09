-- Delete a tenant's endpoint (its deliveries and named tenants go with
-- it: ON DELETE CASCADE).
-- $1 the endpoint, $2 the tenant.
DELETE FROM wa_server_webhook_endpoints WHERE id = $1 AND tenant_id = $2
