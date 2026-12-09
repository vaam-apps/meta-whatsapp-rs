-- A tenant's signup attempt on a WABA.
-- $1 the WABA, $2 the tenant.
-- The returned columns are those `attempt_row` reads, the same in
-- attempt.sql and attempts.sql: keep them identical.
SELECT waba_id, tenant_id, failed_step, session, finish_kind, created_at, updated_at
FROM wa_server_signup_attempts
WHERE waba_id = $1 AND tenant_id = $2
