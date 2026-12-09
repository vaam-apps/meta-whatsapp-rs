-- Record an event in the outbox: one call of migration 12's
-- `wa_server_event_insert_v1` (`PgEventStore::insert`; the dedup key of a
-- keyless event's earlier occurrence given up, the routing checked again
-- under `FOR KEY SHARE`, the stream's next sequence drawn and the row
-- inserted, with a lock wait of at most 2 s). Answers the row's sequence
-- and tenant (NULL when kept operator-only), or no row when the dedup key
-- is stored already.
-- $1 id, $2 dedup key, $3 the routed tenant (only with a guard), $4 the
-- phone number id, $5 the WABA id, $6 the event type, $7 the data (JSON
-- text), $8 its size in bytes, $9 the guard's `first_onboarding` second
-- (NULL for an undated event), $10 the dedup window's end, $11 the
-- guarded number, $12 the guarded WABA, $13 the guard's `after_move`
-- second, $14 its `undated_moved_by`, $15 the received media id, $16 the
-- contacts (NULL when it names nobody), $17 the dedup window's now.
SELECT sequence, tenant_id
FROM wa_server_event_insert_v1($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13,
  $14, $15, $16, $17)
