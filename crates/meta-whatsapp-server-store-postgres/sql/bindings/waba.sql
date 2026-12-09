-- A WABA's binding.
-- $1 the WABA.
-- The returned columns are those `waba_row` reads, the same in waba.sql,
-- all_wabas.sql and wabas.sql: keep them identical.
SELECT waba_id, tenant_id, credit_allocation_id, attached_at, generation,
  previous_tenant_unbound_at
FROM wa_server_wabas WHERE waba_id = $1
