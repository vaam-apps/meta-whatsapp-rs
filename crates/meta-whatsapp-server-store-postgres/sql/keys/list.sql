-- A page of the API keys of a scope, in key id order.
-- $1 kind, $2 the tenant (a tenant scope's; NULL for the platform and
-- admin scopes), $3 the cursor (the last key id of the page before, NULL
-- for the first), $4 the limit (one more than the page).
-- The returned columns are those `key_row` reads, the same in every
-- statement of keys/ that returns a key: keep them identical.
SELECT key_id, secret_sha256, kind, tenant_id, all_tenants, allowed_tenants,
  scopes, name, created_at, expires_at, revoked_at, last_used_at
FROM wa_server_api_keys
WHERE kind = $1 AND ($2::text IS NULL OR tenant_id = $2)
AND ($3::text IS NULL OR key_id > $3) ORDER BY key_id LIMIT $4
