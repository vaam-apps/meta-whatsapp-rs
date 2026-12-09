-- Save a tenant's failed signup attempt on a WABA. Written only from the
-- binding's row, held by the attempt's tenant, locked `FOR KEY SHARE` (an
-- unbind waits, and one committed first leaves nothing to write from); a
-- replacement of the same tenant's attempt keeps when it began. Answers a
-- row when saved.
-- $1 the WABA, $2 the tenant, $3 the failed step, $4 the session (jsonb),
-- $5 the finish kind or NULL.
WITH held AS (
  SELECT waba_id, tenant_id FROM wa_server_wabas
  WHERE waba_id = $1 AND tenant_id = $2 FOR KEY SHARE
)
INSERT INTO wa_server_signup_attempts
  (waba_id, tenant_id, failed_step, session, finish_kind)
SELECT waba_id, tenant_id, $3, $4, $5 FROM held
ON CONFLICT (waba_id) DO UPDATE SET
  created_at = CASE WHEN wa_server_signup_attempts.tenant_id = EXCLUDED.tenant_id
    THEN wa_server_signup_attempts.created_at ELSE now() END,
  tenant_id = EXCLUDED.tenant_id, failed_step = EXCLUDED.failed_step,
  session = EXCLUDED.session, finish_kind = EXCLUDED.finish_kind,
  updated_at = now()
RETURNING 1
