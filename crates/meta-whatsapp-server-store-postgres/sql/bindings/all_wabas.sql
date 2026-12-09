-- A page of every tenant's WABA bindings, in WABA id order.
-- $1 the cursor (the last WABA id of the page before, NULL for the
-- first), $2 the limit (one more than the page).
-- The returned columns are those `waba_row` reads, the same in waba.sql,
-- all_wabas.sql and wabas.sql: keep them identical.
SELECT waba_id, tenant_id, credit_allocation_id, attached_at, generation,
  previous_tenant_unbound_at
FROM wa_server_wabas
WHERE ($1::text IS NULL OR waba_id > $1) ORDER BY waba_id LIMIT $2
