-- A page of a tenant's events, with its stream's bounds
-- (`PgEventStore::page`). One statement, so the rows and the stream's
-- bounds come from one snapshot. The rows are chosen from their sizes;
-- only theirs are read in full. An empty page is one row of bounds, its
-- event columns NULL.
--
-- Cost: the window's frame ends at the current row and needs no
-- partition size, so it streams over the primary key's order and the
-- `LIMIT` stops the scan. A page reads its own rows, with or without
-- `after` (EXPLAIN ANALYZE on Postgres 18: 52 index rows of a 300 000-event
-- stream, a first poll included). A filter reads on until it has filled
-- the page, the whole stream past `after` at worst (a first poll whose
-- filter matches nothing), once: `next_after` then moves to the stream's
-- high water. Keep both properties if this query changes: no
-- `PARTITION BY`, no window function that needs the partition's end
-- (`ntile`, `percent_rank`, ...).
--
-- $1 the tenant (its stream), $2 after this sequence (NULL: from the
-- purged prefix), $3 the event types (NULL: all), $4 the phone number id
-- (NULL: all), $5 the most events, $6 the most bytes of data (the first
-- row always fits).
WITH bounds AS (
  SELECT COALESCE(max(purged_through), 0) AS purged_through,
         COALESCE(max(last_sequence), 0) AS high_water
  FROM wa_server_event_streams WHERE stream = $1
), candidates AS (
  SELECT e.sequence,
         row_number() OVER w AS n,
         sum(e.data_bytes) OVER w AS running
  FROM wa_server_events e, bounds b
  WHERE e.stream = $1 AND e.sequence > COALESCE($2::bigint, b.purged_through)
    AND ($3::text[] IS NULL OR e.event_type = ANY($3))
    AND ($4::text IS NULL OR e.phone_number_id = $4)
  WINDOW w AS (ORDER BY e.sequence ROWS UNBOUNDED PRECEDING)
  ORDER BY e.sequence LIMIT $5 + 1
), kept AS (
  SELECT sequence FROM candidates
  WHERE n <= $5 AND (n = 1 OR running <= $6)
)
SELECT b.purged_through, b.high_water,
       (SELECT count(*) FROM candidates) > (SELECT count(*) FROM kept) AS more,
       e.sequence, e.id, e.tenant_id, e.phone_number_id, e.waba_id,
       e.event_type, e.data::text AS data, e.created_at
FROM bounds b
LEFT JOIN kept k ON true
LEFT JOIN wa_server_events e ON e.stream = $1 AND e.sequence = k.sequence
ORDER BY e.sequence
