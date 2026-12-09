-- A WABA's numbers, in id order (at most the 1,000 an attach binds; the
-- limit is 1001).
-- $1 the WABA.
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
WHERE n.waba_id = $1 ORDER BY n.phone_number_id LIMIT 1001
