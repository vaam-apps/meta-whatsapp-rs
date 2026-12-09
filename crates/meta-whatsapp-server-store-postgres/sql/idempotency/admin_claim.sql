-- Claim an operator's idempotency key (`wa_server_admin_idempotency`,
-- the scope `admin/<key id>`).
-- One call of migration 12's function: the key is claimed (inserted, or
-- an expired row replaced), else its live row is read; a row released
-- between the two is claimed again, three rounds at most. Answers one row,
-- `claimed` true, or `claimed` false with the live row's request digest,
-- state, whether its lease expired and its kept answer; no row when the
-- key kept changing under concurrent requests.
-- $1 the scope, $2 the key, $3 the request's SHA-256, $4 the claim id,
-- $5 the lease and $6 the time to live, in seconds.
SELECT claimed, request_sha256, state, lease_expired, response_status, response_body
FROM wa_server_admin_idempotency_claim_v1($1, $2, $3, $4, $5, $6)
