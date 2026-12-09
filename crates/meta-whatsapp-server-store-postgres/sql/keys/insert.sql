-- Insert an API key, or nothing when its id is taken (no row returned).
-- $1 key id, $2 SHA-256 of the secret, $3 kind (tenant, platform,
-- admin), $4 its tenant (a tenant key's), $5 all tenants (a platform
-- key's), $6 the tenants it is allowed (a platform key's), $7 scopes,
-- $8 name, $9 expiry or NULL.
-- The returned columns are those `key_row` reads, the same in every
-- statement of keys/ that returns a key: keep them identical.
INSERT INTO wa_server_api_keys
(key_id, secret_sha256, kind, tenant_id, all_tenants, allowed_tenants, scopes, name,
 expires_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
ON CONFLICT (key_id) DO NOTHING
RETURNING key_id, secret_sha256, kind, tenant_id, all_tenants, allowed_tenants,
  scopes, name, created_at, expires_at, revoked_at, last_used_at
