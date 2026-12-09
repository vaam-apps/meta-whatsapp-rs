-- A tenant by id.
-- $1 id.
SELECT id, name, status, created_at, updated_at FROM wa_server_tenants WHERE id = $1
