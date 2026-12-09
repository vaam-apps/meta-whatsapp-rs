-- Set a tenant's OTP settings (the key `otp` of its `settings`).
-- $1 id, $2 the settings (jsonb).
UPDATE wa_server_tenants SET settings = jsonb_set(settings, '{otp}', $2),
updated_at = now() WHERE id = $1
