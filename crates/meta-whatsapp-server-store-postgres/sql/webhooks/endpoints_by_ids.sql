-- The endpoints of a claim's deliveries.
-- $1 the endpoint ids (text[]).
-- The returned columns are those `endpoint_row` reads, the same in every
-- statement of webhooks/ that returns an endpoint: keep them identical.
SELECT id, tenant_id, url, event_types, enabled, disabled_reason,
  secret, previous_secret, previous_secret_until, cursor, failing_since, created_at, updated_at,
  named_tenants
FROM wa_server_webhook_endpoints WHERE id = ANY($1)
