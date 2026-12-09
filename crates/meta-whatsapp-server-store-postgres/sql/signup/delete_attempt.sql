-- Delete a tenant's signup attempt on a WABA.
-- $1 the WABA, $2 the tenant.
DELETE FROM wa_server_signup_attempts WHERE waba_id = $1 AND tenant_id = $2
