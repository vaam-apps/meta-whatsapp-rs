-- Set the status of a WABA's numbers only while its binding is as a
-- `BindingEpoch` read it. The WABA's row, as the epoch read it, locked
-- `FOR KEY SHARE`: an unbinding (the row's delete, and its numbers') waits
-- for this update, and one committed before it leaves no row to find.
-- Only then its numbers. Answers whether the binding was held.
-- $1 the WABA, $2 its tenant, $3 its `attached_at`, $4 the status, $5 its
-- `generation`.
WITH held AS (
  SELECT waba_id FROM wa_server_wabas
  WHERE waba_id = $1 AND tenant_id = $2 AND attached_at = $3 AND generation = $5
  FOR KEY SHARE
), marked AS (
  UPDATE wa_server_numbers n SET status = $4, updated_at = now()
  FROM held WHERE n.waba_id = held.waba_id
  RETURNING 1
)
SELECT EXISTS (SELECT 1 FROM held)
