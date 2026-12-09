-- Record a WABA's credit allocation only while its binding is as a
-- `BindingEpoch` read it. One statement: the row as the epoch read it, or
-- nothing.
-- $1 the WABA, $2 its tenant, $3 its `attached_at`, $4 its `generation`,
-- $5 the allocation config id.
UPDATE wa_server_wabas SET credit_allocation_id = $5
WHERE waba_id = $1 AND tenant_id = $2 AND attached_at = $3 AND generation = $4
