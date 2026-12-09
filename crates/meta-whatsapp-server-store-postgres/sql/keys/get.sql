-- An API key by id.
-- $1 key id.
-- The returned columns are those `key_row` reads, the same in every
-- statement of keys/ that returns a key: keep them identical.
SELECT key_id, secret_sha256, kind, tenant_id, all_tenants, allowed_tenants,
  scopes, name, created_at, expires_at, revoked_at, last_used_at
FROM wa_server_api_keys WHERE key_id = $1
