-- Keep the answer of an operator's claimed idempotency key.
-- $1 the scope, $2 the key, $3 the claim id, $4 the status, $5 the body.
UPDATE wa_server_admin_idempotency SET state = 'completed', response_status = $4,
response_body = $5 WHERE tenant_id = $1 AND idempotency_key = $2 AND claim = $3
