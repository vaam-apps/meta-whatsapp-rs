-- Whether an endpoint is the tenant's: a row when it is.
-- $1 the endpoint, $2 the tenant.
SELECT 1 FROM wa_server_webhook_endpoints WHERE id = $1 AND tenant_id = $2
