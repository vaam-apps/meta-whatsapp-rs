-- Create a tenant, or nothing when its id is taken (no row returned).
-- $1 id, $2 name.
INSERT INTO wa_server_tenants (id, name) VALUES ($1, $2)
ON CONFLICT (id) DO NOTHING
RETURNING id, name, status, created_at, updated_at
