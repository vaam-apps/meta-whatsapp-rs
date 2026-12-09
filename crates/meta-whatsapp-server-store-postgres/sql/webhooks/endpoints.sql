-- A page of a tenant's endpoints, in id order.
-- $1 the tenant, $2 the cursor (the last endpoint id of the page before,
-- NULL for the first), $3 the limit (one more than the page).
-- The returned columns are those `endpoint_row` reads, the same in every
-- statement of webhooks/ that returns an endpoint: keep them identical.
SELECT id, tenant_id, url, event_types, enabled, disabled_reason,
  secret, previous_secret, previous_secret_until, cursor, failing_since, created_at, updated_at,
  named_tenants
FROM wa_server_webhook_endpoints
WHERE tenant_id = $1 AND ($2::text IS NULL OR id > $2) ORDER BY id LIMIT $3
