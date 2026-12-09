-- Erase a tenant's events naming any of some identities on a number
-- (`Outbox::erase_contacts`, roadmap M2f; `ERASE_SQL`). The tenant's own
-- rows only: `tenant_id = $1` never matches an operator-only row (`NULL`;
-- design D89). The tenant is read by `tenant_id` (no index leads with it),
-- not `stream` (the primary key's first column), so that the planner's
-- only index is `wa_server_events_contacts_idx` (the live test
-- `live_postgres_the_erasure_probes_the_contacts_index` pins the plan).
-- $1 the tenant, $2 the phone number id, $3 the identities (text[]).
DELETE FROM wa_server_events
WHERE tenant_id = $1 AND phone_number_id = $2
  AND contacts && $3::text[]
