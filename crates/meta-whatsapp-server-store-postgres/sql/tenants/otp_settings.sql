-- A tenant's OTP settings: the key `otp` of its `settings` (roadmap M3c),
-- SQL NULL when it has none; no row when there is no such tenant.
-- $1 id.
SELECT settings -> 'otp' AS otp FROM wa_server_tenants WHERE id = $1
