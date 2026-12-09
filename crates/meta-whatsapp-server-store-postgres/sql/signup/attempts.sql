-- A page of a tenant's signup attempts, in WABA id order.
-- $1 the tenant, $2 the cursor (the last WABA id of the page before,
-- NULL for the first), $3 the limit (one more than the page).
-- The returned columns are those `attempt_row` reads, the same in
-- attempt.sql and attempts.sql: keep them identical.
SELECT waba_id, tenant_id, failed_step, session, finish_kind, created_at, updated_at
FROM wa_server_signup_attempts
WHERE tenant_id = $1 AND ($2::text IS NULL OR waba_id > $2)
ORDER BY waba_id LIMIT $3
