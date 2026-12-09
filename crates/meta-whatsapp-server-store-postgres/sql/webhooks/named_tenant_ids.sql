-- An endpoint's set of named tenants, read under its row's lock
-- (`lock_endpoint.sql`, `lock_if_reached`).
-- $1 the endpoint.
SELECT tenant_id FROM wa_server_webhook_endpoint_tenants WHERE endpoint_id = $1
