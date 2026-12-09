-- Create a tenant's endpoint: one call of migration 12's
-- `wa_server_webhook_endpoint_create_v1` (the tenant locked `FOR
-- UPDATE`, which serializes creations and the tenant's deletion with it;
-- its endpoints counted; the named tenants locked `FOR SHARE`; the rows
-- inserted). Answers one row: `outcome` (`created`, `no_such_tenant`,
-- `limit_reached` or `named_tenant_gone`, nothing written but for
-- `created`), and for `created` the endpoint and its named tenants with
-- their cursors (`named_tenant_ids` and `named_cursors`, in tenant order).
-- $1 id, $2 tenant, $3 url, $4 event types, $5 the sealed secret, $6
-- the cursor, $7 now, $8 the named tenants (NULL: an endpoint of its
-- tenant's own events), $9 their cursors, $10 the most endpoints a tenant
-- may hold.
-- The returned columns are those `endpoint_row` reads, the same in every
-- statement of webhooks/ that returns an endpoint: keep them identical.
SELECT r.outcome, (r.endpoint).id, (r.endpoint).tenant_id, (r.endpoint).url,
  (r.endpoint).event_types, (r.endpoint).enabled, (r.endpoint).disabled_reason,
  (r.endpoint).secret, (r.endpoint).previous_secret, (r.endpoint).previous_secret_until,
  (r.endpoint).cursor, (r.endpoint).failing_since, (r.endpoint).created_at,
  (r.endpoint).updated_at, (r.endpoint).named_tenants,
  r.named_tenant_ids, r.named_cursors
FROM wa_server_webhook_endpoint_create_v1($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) r
