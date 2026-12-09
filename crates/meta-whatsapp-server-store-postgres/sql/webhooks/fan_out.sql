-- Fan a tenant's events out to an endpoint once: one call of migration
-- 12's `wa_server_webhook_fan_out_v1` (the row holding the stream's
-- cursor locked while it is the value read, the deliveries recorded, the
-- cursor moved). Answers false, nothing written, when the cursor moved.
-- $1 the endpoint, $2 the tenant, $3 the cursor read, $4 the new cursor;
-- the deliveries, one array per column, in order: $5 ids, $6 event ids,
-- $7 sequences, $8 event types, $9 creation times, $10 give-up times.
SELECT wa_server_webhook_fan_out_v1($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
