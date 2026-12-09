-- Release an operator's claimed idempotency key: a released key has no
-- row.
-- $1 the scope, $2 the key, $3 the claim id.
DELETE FROM wa_server_admin_idempotency
WHERE tenant_id = $1 AND idempotency_key = $2 AND claim = $3
