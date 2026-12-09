-- Revoke an API key of a scope (a revoked key keeps its first revocation
-- time).
-- $1 key id, $2 kind, $3 the tenant (a tenant scope's, else NULL).
UPDATE wa_server_api_keys SET revoked_at = COALESCE(revoked_at, now())
WHERE key_id = $1 AND kind = $2 AND ($3::text IS NULL OR tenant_id = $3)
