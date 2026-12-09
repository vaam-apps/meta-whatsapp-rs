-- A binding's WABA row (`PgStore::bind_waba`, after `lock_tenant.sql`):
-- insert it, or lock the existing row, move its generation (a refresh:
-- rolled back by the caller when the row is another tenant's) and read
-- its tenant: two tenants racing for a new WABA serialize here, and the
-- second sees the first's binding. Answers the row's tenant and
-- generation (1: a new binding).
-- $1 the WABA, $2 the tenant.
INSERT INTO wa_server_wabas (waba_id, tenant_id, previous_tenant_unbound_at)
VALUES ($1, $2, NULL)
ON CONFLICT (waba_id) DO UPDATE SET generation = wa_server_wabas.generation + 1
RETURNING tenant_id, generation
