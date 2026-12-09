-- Rename a tenant and/or change its status (NULL keeps the value).
-- $1 id, $2 the new name or NULL, $3 the new status or NULL.
UPDATE wa_server_tenants SET name = COALESCE($2, name),
status = COALESCE($3, status), updated_at = now() WHERE id = $1
RETURNING id, name, status, created_at, updated_at
