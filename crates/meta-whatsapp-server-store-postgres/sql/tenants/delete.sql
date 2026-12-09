-- Delete a tenant, unless it holds a WABA: one call of migration 12's
-- `wa_server_tenant_delete_v1` (the tenant locked `FOR UPDATE`, which
-- serializes it with a binding, then its deletion and what goes with it,
-- in one transaction). Answers `not_found`, `has_wabas` or `deleted`.
-- $1 id.
SELECT wa_server_tenant_delete_v1($1) AS outcome
