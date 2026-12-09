-- The first statement of a binding (`PgStore::bind_waba`): the tenant,
-- locked `FOR KEY SHARE` for the binding's transaction. `delete_tenant`
-- locks the row `FOR UPDATE`, so the two serialize, and a tenant deleted
-- first is no row here (`NoSuchTenant`) rather than a foreign key's error.
-- $1 the tenant.
SELECT 1 FROM wa_server_tenants WHERE id = $1 FOR KEY SHARE
