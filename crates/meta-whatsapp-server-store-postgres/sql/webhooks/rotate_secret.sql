-- Rotate a tenant's endpoint's signing secret: the current one becomes
-- the previous, valid until a time.
-- $1 the endpoint, $2 the tenant, $3 the new sealed secret, $4 the
-- previous one's end, $5 now.
-- The returned columns are those `endpoint_row` reads, the same in every
-- statement of webhooks/ that returns an endpoint: keep them identical.
UPDATE wa_server_webhook_endpoints SET
  previous_secret = secret, previous_secret_until = $4, secret = $3, updated_at = $5
WHERE id = $1 AND tenant_id = $2
RETURNING id, tenant_id, url, event_types, enabled, disabled_reason,
  secret, previous_secret, previous_secret_until, cursor, failing_since, created_at, updated_at,
  named_tenants
