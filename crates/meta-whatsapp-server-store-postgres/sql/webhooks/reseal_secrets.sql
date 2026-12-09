-- Re-seal an endpoint's secrets, only while they are as read. One
-- statement: Postgres re-checks the `WHERE` on the row's newest version
-- after waiting for a concurrent rotation's lock.
-- $1 the endpoint, $2 the secret read, $3 the previous secret read (or
-- NULL), $4 the new secret, $5 the new previous secret (or NULL).
UPDATE wa_server_webhook_endpoints SET secret = $4, previous_secret = $5
WHERE id = $1 AND secret = $2 AND previous_secret IS NOT DISTINCT FROM $3
