-- The first statement of `lock_if_reached`: the tenant's endpoint's row,
-- locked `FOR UPDATE` for the caller's transaction, and whether it has a
-- set of named tenants (no row: no such endpoint). Its set is read next
-- (`named_tenant_ids.sql`), under this lock, so no other change of it
-- slips in before the caller's write in the same transaction.
-- $1 the endpoint, $2 the tenant.
SELECT named_tenants FROM wa_server_webhook_endpoints
WHERE id = $1 AND tenant_id = $2 FOR UPDATE
