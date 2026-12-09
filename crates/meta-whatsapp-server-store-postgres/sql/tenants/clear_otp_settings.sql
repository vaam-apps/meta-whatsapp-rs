-- Remove a tenant's OTP settings (the key `otp` of its `settings`).
-- $1 id.
UPDATE wa_server_tenants SET settings = settings - 'otp', updated_at = now()
WHERE id = $1
