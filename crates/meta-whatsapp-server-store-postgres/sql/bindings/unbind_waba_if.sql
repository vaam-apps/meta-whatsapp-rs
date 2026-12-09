-- Delete the binding of a WABA only as a `BindingEpoch` read it: a
-- binding made since has another `attached_at`, one refreshed since
-- another `generation`. One statement: the row is deleted only as the
-- epoch read it.
-- $1 the WABA, $2 its tenant, $3 its `attached_at`, $4 its
-- `generation`.
-- Its tombstone is left in the same statement: the tenant it was unbound
-- from, now, and the binding's `previous_tenant_unbound_at` (roadmap S2b).
-- Its numbers go with it (ON DELETE CASCADE), and each number's tombstone
-- (roadmap M2h) is left by migration 5's trigger,
-- `wa_server_numbers_released`, in the same statement: for every row
-- deleted from `wa_server_numbers` (this cascade, a binding that no
-- longer lists it, and the same deletions by a replica of the previous
-- release during a rolling deploy, which writes no tombstone of its own),
-- the tenant, now, and its `previous_tenant_released_at` replace the
-- tombstone the number had. Answers how many bindings went (0 or 1).
--
-- The statement is the same as that of `unbind_waba_if.sql` but for the
-- condition on the deleted row: keep the two identical otherwise.
WITH gone AS (
  DELETE FROM wa_server_wabas WHERE waba_id = $1
    AND tenant_id = $2 AND attached_at = $3 AND generation = $4
  RETURNING waba_id, tenant_id, previous_tenant_unbound_at
), kept AS (
  INSERT INTO wa_server_waba_tombstones
    (waba_id, tenant_id, unbound_at, previous_tenant_unbound_at)
  SELECT waba_id, tenant_id, now(), previous_tenant_unbound_at FROM gone
  ON CONFLICT (waba_id) DO UPDATE SET tenant_id = EXCLUDED.tenant_id,
    unbound_at = EXCLUDED.unbound_at,
    previous_tenant_unbound_at = EXCLUDED.previous_tenant_unbound_at
  RETURNING 1
)
SELECT count(*) FROM gone
