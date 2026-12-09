-- One event by its unique id, in the tenant's own stream only: another
-- tenant's row, or an operator-only one (`tenant_id` NULL), is not read.
-- $1 the event id, $2 the tenant.
SELECT sequence, id, tenant_id, phone_number_id, waba_id, event_type,
       data::text AS data, created_at
FROM wa_server_events WHERE id = $1 AND tenant_id = $2
