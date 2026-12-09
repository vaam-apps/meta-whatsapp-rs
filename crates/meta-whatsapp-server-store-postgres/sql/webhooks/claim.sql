-- Claim the due deliveries: each tenant's oldest due delivery (of an
-- active tenant, on an enabled endpoint, neither busy), locked `FOR
-- UPDATE SKIP LOCKED`, leased and stamped with the claim's token in one
-- statement; at most a limit of them, the oldest first.
-- $1 now, $2 the lease's end, $3 the busy tenants (text[]), $4 the busy
-- endpoints (text[]), $5 the limit, $6 the claim's token.
-- The returned columns are those `delivery_row` reads, the same in every
-- statement of webhooks/ that returns a delivery: keep them identical.
WITH picked AS (
  SELECT d.id FROM (
    SELECT u.tenant_id FROM (
      SELECT e.tenant_id FROM wa_server_webhook_endpoints e WHERE e.enabled
      UNION
      SELECT c.tenant_id FROM wa_server_webhook_endpoint_tenants c
      JOIN wa_server_webhook_endpoints e ON e.id = c.endpoint_id WHERE e.enabled
    ) u JOIN wa_server_tenants t ON t.id = u.tenant_id
    WHERE t.status = 'active' AND NOT (u.tenant_id = ANY($3))
  ) tn
  CROSS JOIN LATERAL (
    SELECT d.id, d.next_attempt_at FROM wa_server_webhook_deliveries d
    JOIN wa_server_webhook_endpoints e ON e.id = d.endpoint_id
    WHERE d.tenant_id = tn.tenant_id AND d.status = 'pending'
      AND d.next_attempt_at <= $1
      AND (d.lease_until IS NULL OR d.lease_until <= $1)
      AND e.enabled AND NOT (d.endpoint_id = ANY($4))
    ORDER BY d.next_attempt_at, d.id LIMIT 1
    FOR UPDATE OF d SKIP LOCKED
  ) d
  ORDER BY d.next_attempt_at, d.id LIMIT $5
)
UPDATE wa_server_webhook_deliveries d SET lease_until = $2, claim = $6
FROM picked WHERE d.id = picked.id
RETURNING d.id, d.endpoint_id, d.tenant_id, d.event_id, d.sequence, d.event_type,
  d.status, d.attempts, d.next_attempt_at, d.give_up_at, d.last_attempt_at, d.last_status,
  d.last_error, d.last_duration_ms, d.created_at
