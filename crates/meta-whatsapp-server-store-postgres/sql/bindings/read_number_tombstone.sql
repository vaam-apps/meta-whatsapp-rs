-- A new number binding (`bind_number.sql` answered true): when another
-- tenant last released it, from its tombstone, and when it begins: not
-- before now, nor before that release. A statement of its own, after the
-- insert, as for the WABA (`read_waba_tombstone.sql`): a release the
-- insert waited for (the row it conflicted with, deleted meanwhile)
-- committed before this statement's snapshot, so its tombstone is seen,
-- and the insert's `now()` (this transaction's start) may precede it.
-- $1 the number.
UPDATE wa_server_numbers n SET previous_tenant_released_at = (
  SELECT CASE WHEN t.tenant_id IS NOT DISTINCT FROM n.tenant_id
              THEN t.previous_tenant_released_at ELSE t.released_at END
  FROM wa_server_number_tombstones t
  WHERE t.phone_number_id = n.phone_number_id),
attached_at = GREATEST(n.attached_at, clock_timestamp(), (
  SELECT t.released_at FROM wa_server_number_tombstones t
  WHERE t.phone_number_id = n.phone_number_id))
WHERE n.phone_number_id = $1
