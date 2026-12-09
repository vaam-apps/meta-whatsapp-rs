-- A page of a tenant's numbers, in id order.
-- $1 the tenant, $2 the cursor (the last phone number id of the page
-- before, NULL for the first), $3 the limit (one more than the page).
-- The returned columns are those `number_row` reads, from
-- `wa_server_numbers n`, the same in number.sql, waba_numbers.sql and
-- numbers.sql: keep them identical. A row written before migration 5 has
-- no `attached_at` of its own, and reads its WABA's (when the binding
-- that lists it began).
SELECT n.phone_number_id, n.waba_id, n.tenant_id, n.status, n.updated_at,
  COALESCE(n.attached_at, (SELECT w.attached_at FROM wa_server_wabas w
    WHERE w.waba_id = n.waba_id)) AS attached_at,
  n.previous_tenant_released_at
FROM wa_server_numbers n
WHERE n.tenant_id = $1 AND ($2::text IS NULL OR n.phone_number_id > $2)
ORDER BY n.phone_number_id LIMIT $3
