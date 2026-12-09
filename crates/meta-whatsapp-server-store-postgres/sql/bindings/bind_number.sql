-- Bind one number of a binding's list. A number bound to another
-- tenant's WABA stays theirs: the conditional update leaves it, and
-- nothing is returned. One already this tenant's keeps its start and its
-- previous tenant (a row from before migration 5, whose start is its
-- WABA's, keeps that one: written down before the row moves to another
-- WABA); the returned flag tells a new row (no updater).
-- $1 the number, $2 the WABA, $3 the tenant.
INSERT INTO wa_server_numbers (phone_number_id, waba_id, tenant_id, status,
  attached_at, previous_tenant_released_at)
VALUES ($1, $2, $3, 'connected', now(), NULL)
ON CONFLICT (phone_number_id) DO UPDATE SET waba_id = EXCLUDED.waba_id,
status = 'connected', updated_at = now(),
attached_at = COALESCE(wa_server_numbers.attached_at,
  (SELECT w.attached_at FROM wa_server_wabas w
   WHERE w.waba_id = wa_server_numbers.waba_id))
WHERE wa_server_numbers.tenant_id = EXCLUDED.tenant_id
RETURNING (xmax::text = '0')
