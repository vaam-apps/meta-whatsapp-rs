-- Change a tenant's endpoint (NULL keeps a value); enabling it clears why
-- it was disabled and since when it was failing.
-- $1 the endpoint, $2 the tenant, $3 url, $4 event types, $5 enabled,
-- $6 now.
-- The returned columns are those `endpoint_row` reads, the same in every
-- statement of webhooks/ that returns an endpoint: keep them identical.
UPDATE wa_server_webhook_endpoints SET
  url = COALESCE($3, url),
  event_types = COALESCE($4, event_types),
  enabled = COALESCE($5, enabled),
  disabled_reason = CASE WHEN $5 THEN NULL ELSE disabled_reason END,
  failing_since = CASE WHEN $5 THEN NULL ELSE failing_since END,
  updated_at = $6
WHERE id = $1 AND tenant_id = $2
RETURNING id, tenant_id, url, event_types, enabled, disabled_reason,
  secret, previous_secret, previous_secret_until, cursor, failing_since, created_at, updated_at,
  named_tenants
