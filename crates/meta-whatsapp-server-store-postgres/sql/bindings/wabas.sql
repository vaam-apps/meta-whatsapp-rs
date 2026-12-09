-- A page of a tenant's WABA bindings, in WABA id order.
-- $1 the tenant, $2 the cursor (the last WABA id of the page before,
-- NULL for the first), $3 the limit (one more than the page).
-- The returned columns are those `waba_row` reads, the same in waba.sql,
-- all_wabas.sql and wabas.sql: keep them identical.
SELECT waba_id, tenant_id, credit_allocation_id, attached_at, generation,
  previous_tenant_unbound_at
FROM wa_server_wabas
WHERE tenant_id = $1 AND ($2::text IS NULL OR waba_id > $2) ORDER BY waba_id LIMIT $3
